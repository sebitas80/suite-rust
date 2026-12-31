"""Lo que hace el instalador: copiar, registrar, reemplazar y volver atrás.

Cada cambio de usuario se anota con su valor anterior en instalacion.json y se deshace al revés.
Lo que necesita administrador (Administrador de tareas) no confía en ese archivo, que cualquier
programa puede tocar: usa rutas fijas y guarda lo anterior en HKLM.

Con SUITE_INSTALADOR_PRUEBA=carpeta nada toca el sistema: archivos en esa carpeta, registro bajo
HKCU\\Software\\SuiteRust\\PruebaInstalador y sin tareas programadas ni avisos a Windows.
"""
import base64
import ctypes
import hashlib
import json
import os
import shutil
import subprocess
import sys
import winreg
from ctypes import wintypes
from pathlib import Path
from xml.sax.saxutils import escape

PRUEBA = os.environ.get("SUITE_INSTALADOR_PRUEBA")
CONGELADO = getattr(sys, "frozen", False)
AQUI = Path(__file__).resolve().parent
CARGA = Path(sys._MEIPASS) / "apps" if CONGELADO else AQUI.parent / "target" / "release"


def _system32():
    b = ctypes.create_unicode_buffer(260)
    ctypes.windll.kernel32.GetSystemDirectoryW(b, 260)
    return Path(b.value)


def _archivos_de_programa():
    # Del registro y no de %ProgramFiles%: una variable de usuario podría mandar la parte con permisos a otra carpeta.
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion", 0,
                        winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as k:
        return Path(winreg.QueryValueEx(k, "ProgramFilesDir")[0])


SYSTEM32 = _system32()
_base = Path(PRUEBA) if PRUEBA else None
PROGRAMAS = (_base / "local" if _base else Path(os.environ["LOCALAPPDATA"])) / "Programs" / "SuiteRust"
DATOS = (_base / "local" if _base else Path(os.environ["LOCALAPPDATA"])) / "SuiteRust"
ARCHIVOS = (_base / "pf" if _base else _archivos_de_programa()) / "SuiteRust"
INICIO = _base / "menu" if _base else Path(os.environ["APPDATA"]) / r"Microsoft\Windows\Start Menu\Programs\Suite Rust"
DIARIO = DATOS / "instalacion.json"

IMAGENES = [".jpg", ".jpeg", ".jpe", ".jfif", ".png", ".gif", ".bmp", ".dib", ".tif", ".tiff", ".ico", ".webp", ".heic",
            ".heif", ".avif", ".jxr", ".wdp", ".dds", ".cr2", ".cr3", ".nef", ".arw", ".dng", ".orf", ".rw2", ".raf"]
MULTIMEDIA = [".mp3", ".m4a", ".aac", ".wav", ".flac", ".wma", ".ogg", ".opus", ".mka", ".m4b", ".aiff", ".aif",
              ".mp4", ".mkv", ".avi", ".mov", ".wmv", ".webm", ".m4v", ".mpg", ".mpeg", ".3gp", ".ts", ".m2ts"]
TEXTOS = [".txt", ".log", ".ini", ".cfg", ".conf", ".md"]
DIBUJOS = [".png", ".jpg", ".jpeg", ".bmp", ".gif"]

PIEZAS = {
    "tareas": {"nombre": "Administrador de tareas", "exe": "tareas.exe",
               "reemplazo": "Ctrl+Mayús+Esc y «Administrador de tareas» abren este."},
    "fotos": {"nombre": "Fotos", "exe": "fotos.exe", "tipos": IMAGENES, "progid": "SuiteRust.Fotos",
              "reemplazo": "Windows te va a pedir que la elijas en Configuración."},
    "reproductor": {"nombre": "Reproductor multimedia", "exe": "reproductor.exe", "tipos": MULTIMEDIA, "progid": "SuiteRust.Reproductor",
                    "reemplazo": "Windows te va a pedir que lo elijas en Configuración."},
    "explorador": {"nombre": "Explorador de archivos", "exe": "explorador.exe",
                   "reemplazo": "Las carpetas abren este. Según tu versión de Windows, Win+E puede seguir abriendo el de Windows."},
    "bloc": {"nombre": "Bloc de notas", "exe": "bloc.exe", "tipos": TEXTOS, "progid": "SuiteRust.Bloc",
             "reemplazo": "Windows te va a pedir que lo elijas en Configuración."},
    "calculadora": {"nombre": "Calculadora", "exe": "calculadora.exe",
                    "reemplazo": "La tecla de calculadora del teclado abre esta. La de Windows sigue en el menú Inicio."},
    # Sin "reemplazo": no hay forma de que ocupen el lugar de la de Windows sin tocar el sistema.
    "recortes": {"nombre": "Recortes", "exe": "recortes.exe"},
    "paint": {"nombre": "Paint", "exe": "paint.exe", "tipos": DIBUJOS, "progid": "SuiteRust.Paint",
              "nota": "Queda en el menú Inicio y en «Abrir con» de las imágenes; el de Windows no se toca."},
    "configuracion": {"nombre": "Configuración", "exe": "configuracion.exe",
                      "nota": "Queda en el menú Inicio; la de Windows sigue estando para lo que solo ella puede."},
}

IFEO = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe"
MARCA_HKLM = r"SOFTWARE\SuiteRust"
WIN_E = r"Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow\command"
# 18 = la tecla de calculadora de los teclados que la tienen.
TECLA_CALCULADORA = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AppKey\18"
DESINSTALAR = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\SuiteRust"
TAREA = "SuiteRustAdministradorDeTareas"
SIN_VENTANA = 0x08000000


# El proceso con permisos solo devuelve un número: no escribe en ninguna ruta que otro pueda cambiar.
MENSAJES = {
    1: "No se pudo completar la operación con permisos de administrador.",
    2: "Cerrá el Administrador de tareas de Suite Rust y probá de nuevo.",
    3: "Windows no dejó crear la tarea programada.",
    4: "No se pudieron copiar los archivos a Archivos de programa.",
}


class Fallo(Exception):
    """Un error para mostrar tal cual."""

    def __init__(self, mensaje, codigo=1):
        super().__init__(mensaje)
        self.codigo = codigo


# ---------- registro ----------

def _ubicar(raiz, clave):
    if PRUEBA:
        return winreg.HKEY_CURRENT_USER, rf"Software\SuiteRust\PruebaInstalador\{raiz}\{clave}"
    return (winreg.HKEY_LOCAL_MACHINE if raiz == "HKLM" else winreg.HKEY_CURRENT_USER), clave


def _abrir(raiz, clave, permisos=winreg.KEY_READ):
    r, c = _ubicar(raiz, clave)
    return winreg.OpenKey(r, c, 0, permisos | winreg.KEY_WOW64_64KEY)


def existe_clave(raiz, clave):
    try:
        with _abrir(raiz, clave):
            return True
    except FileNotFoundError:
        return False


def leer(raiz, clave, nombre):
    """(dato, tipo) o None."""
    try:
        with _abrir(raiz, clave) as k:
            return winreg.QueryValueEx(k, nombre)
    except FileNotFoundError:
        return None


def poner(raiz, clave, nombre, dato, tipo=winreg.REG_SZ):
    r, c = _ubicar(raiz, clave)
    with winreg.CreateKeyEx(r, c, 0, winreg.KEY_WRITE | winreg.KEY_WOW64_64KEY) as k:
        winreg.SetValueEx(k, nombre, 0, tipo, dato)


def borrar_valor(raiz, clave, nombre):
    try:
        with _abrir(raiz, clave, winreg.KEY_SET_VALUE) as k:
            winreg.DeleteValue(k, nombre)
    except FileNotFoundError:
        pass


def borrar_si_vacia(raiz, clave):
    try:
        with _abrir(raiz, clave) as k:
            subclaves, valores, _ = winreg.QueryInfoKey(k)
        if not subclaves and not valores:
            r, c = _ubicar(raiz, clave)
            winreg.DeleteKeyEx(r, c, winreg.KEY_WOW64_64KEY, 0)
    except FileNotFoundError:
        pass


def borrar_arbol(raiz, clave):
    """Solo para claves propias de la suite."""
    try:
        with _abrir(raiz, clave) as k:
            hijas = [winreg.EnumKey(k, i) for i in range(winreg.QueryInfoKey(k)[0])]
    except FileNotFoundError:
        return
    for h in hijas:
        borrar_arbol(raiz, rf"{clave}\{h}")
    r, c = _ubicar(raiz, clave)
    winreg.DeleteKeyEx(r, c, winreg.KEY_WOW64_64KEY, 0)


def _a_json(valor):
    if valor is None:
        return None
    dato, tipo = valor
    if isinstance(dato, bytes):
        return [{"b64": base64.b64encode(dato).decode()}, tipo]
    return [dato, tipo]


def _de_json(valor):
    dato, tipo = valor
    if isinstance(dato, dict):
        dato = base64.b64decode(dato["b64"])
    return dato, tipo


class Cambios:
    """Lo que se hizo al instalar una pieza, para deshacerlo."""

    def __init__(self, lista=None):
        self.lista = lista if lista is not None else []
        # Claves que creó otra pieza ya instalada: quien las use también las anota, así las borra
        # la última que se quite (mientras quede algo adentro no se tocan).
        self.compartidas = {k for p in leer_diario().values() for c in p.get("cambios", []) if c["t"] == "valor" for k in c["creadas"]}

    def valor(self, clave, nombre, dato, tipo=winreg.REG_SZ):
        partes = clave.split("\\")
        rutas = ["\\".join(partes[:i]) for i in range(1, len(partes) + 1)]
        creadas = [r for r in rutas if r in self.compartidas or not existe_clave("HKCU", r)]
        antes = leer("HKCU", clave, nombre)
        poner("HKCU", clave, nombre, dato, tipo)
        self.lista.append({"t": "valor", "c": clave, "n": nombre, "antes": _a_json(antes), "creadas": creadas,
                           "puesto": _a_json(leer("HKCU", clave, nombre))})

    def quitar_valor(self, clave, nombre):
        """Saca un valor que estorba; al deshacer vuelve."""
        antes = leer("HKCU", clave, nombre)
        if antes is not None:
            borrar_valor("HKCU", clave, nombre)
            self.lista.append({"t": "valor", "c": clave, "n": nombre, "antes": _a_json(antes), "creadas": [], "puesto": None})

    def arbol(self, clave):
        """Una clave propia: al deshacer se borra entera, con lo que Windows le haya agregado."""
        self.lista.append({"t": "arbol", "c": clave})

    def archivo(self, ruta):
        self.lista.append({"t": "archivo", "p": str(ruta)})

    def deshacer(self):
        for c in reversed(self.lista):
            if c["t"] == "valor":
                # Si otro programa lo cambió después de instalar, su valor se respeta.
                if _a_json(leer("HKCU", c["c"], c["n"])) == c["puesto"]:
                    if c["antes"] is None:
                        borrar_valor("HKCU", c["c"], c["n"])
                    else:
                        poner("HKCU", c["c"], c["n"], *_de_json(c["antes"]))
                for clave in reversed(c["creadas"]):
                    borrar_si_vacia("HKCU", clave)
            elif c["t"] == "arbol":
                borrar_arbol("HKCU", c["c"])
            else:
                ruta = Path(c["p"])
                try:
                    ruta.unlink(missing_ok=True)
                except PermissionError:
                    raise Fallo(f"Cerrá {ruta.stem} y probá de nuevo.") from None
                if ruta.parent.exists() and not any(ruta.parent.iterdir()):
                    ruta.parent.rmdir()
        self.lista = []


def leer_diario():
    try:
        return json.loads(DIARIO.read_text(encoding="utf-8"))
    except (FileNotFoundError, json.JSONDecodeError):
        return {}


def guardar_diario(d):
    if not d:
        DIARIO.unlink(missing_ok=True)
        return
    DIARIO.parent.mkdir(parents=True, exist_ok=True)
    temporal = DIARIO.with_suffix(".tmp")
    temporal.write_text(json.dumps(d, indent=1), encoding="utf-8")
    temporal.replace(DIARIO)


# ---------- archivos y accesos directos ----------

def _sumas():
    if not CONGELADO:
        return None
    import sumas  # generado al construir
    return sumas.SUMAS


def copiar(nombre, destino):
    """Copia un ejecutable de la suite y comprueba que llegó el mismo que se compiló."""
    origen = CARGA / nombre
    if not origen.is_file():
        raise Fallo(f"Falta {nombre} en el instalador.", 4)
    destino.parent.mkdir(parents=True, exist_ok=True)
    try:
        shutil.copyfile(origen, destino)
    except OSError:
        raise Fallo(f"No se pudo copiar {nombre}: cerralo si está abierto y probá de nuevo.", 4) from None
    esperado = _sumas()
    if esperado is not None and hashlib.sha256(destino.read_bytes()).hexdigest() != esperado[nombre]:
        destino.unlink()
        raise Fallo(f"{nombre} se copió mal o alguien lo cambió; no se instaló.", 4)


def acceso_directo(ruta, destino, icono):
    ruta.parent.mkdir(parents=True, exist_ok=True)
    orden = ("$a = (New-Object -ComObject WScript.Shell).CreateShortcut($env:SR_LNK); $a.TargetPath = $env:SR_DESTINO; "
             "$a.IconLocation = $env:SR_ICONO + ',0'; $a.Save()")
    entorno = dict(os.environ, SR_LNK=str(ruta), SR_DESTINO=str(destino), SR_ICONO=str(icono))
    powershell = SYSTEM32 / r"WindowsPowerShell\v1.0\powershell.exe"
    r = subprocess.run([str(powershell), "-NoProfile", "-NonInteractive", "-Command", orden], env=entorno,
                       creationflags=SIN_VENTANA, capture_output=True)
    if r.returncode or not ruta.exists():
        raise Fallo("No se pudo crear el acceso directo del menú Inicio.")


def _avisar_a_windows():
    if not PRUEBA:
        # SHCNE_ASSOCCHANGED: cambió quién abre qué.
        ctypes.windll.shell32.SHChangeNotify(0x08000000, 0, None, None)


# ---------- piezas de usuario ----------

def _comando(exe, argumento=True):
    return f'"{exe}" "%1"' if argumento else f'"{exe}"'


def _registrar_tipos(c, pieza, exe, predeterminable):
    p = PIEZAS[pieza]
    progid = p["progid"]
    base = rf"Software\Classes\{progid}"
    c.arbol(base)
    c.valor(base, "", f"Archivo de {p['nombre']}")
    c.valor(rf"{base}\DefaultIcon", "", f"{exe},0")
    c.valor(rf"{base}\shell\open\command", "", _comando(exe))
    for ext in p["tipos"]:
        c.valor(rf"Software\Classes\{ext}\OpenWithProgids", progid, b"", winreg.REG_NONE)
    if not predeterminable:
        return
    capacidades = rf"Software\SuiteRust\Instalado\{pieza}\Capabilities"
    c.arbol(rf"Software\SuiteRust\Instalado\{pieza}")
    c.valor(capacidades, "ApplicationName", f"{p['nombre']} (Suite Rust)")
    c.valor(capacidades, "ApplicationDescription", f"{p['nombre']} de Suite Rust")
    for ext in p["tipos"]:
        c.valor(rf"{capacidades}\FileAssociations", ext, progid)
    c.valor(r"Software\RegisteredApplications", nombre_registrado(pieza), capacidades)


def nombre_registrado(pieza):
    return f"SuiteRust {PIEZAS[pieza]['nombre']}"


def _reemplazar_explorador(c, exe):
    for clase in ("Directory", "Drive"):
        base = rf"Software\Classes\{clase}\shell"
        c.arbol(rf"{base}\suiterust")
        c.valor(rf"{base}\suiterust", "", "Abrir con Explorador de Suite Rust")
        c.valor(rf"{base}\suiterust\command", "", _comando(exe))
        c.valor(base, "", "suiterust")
    # Win+E: el valor vacío tapa al DelegateExecute de Windows.
    c.valor(WIN_E, "", _comando(exe, False))
    c.valor(WIN_E, "DelegateExecute", "")


def _reemplazar_tecla_calculadora(c, exe):
    # La clave admite una sola forma de decir qué abrir: las otras se sacan mientras esté instalada.
    for nombre in ("Association", "RegisteredApp"):
        c.quitar_valor(TECLA_CALCULADORA, nombre)
    ruta = str(exe)
    c.valor(TECLA_CALCULADORA, "ShellExecute", f'"{ruta}"' if " " in ruta else ruta)


def _instalar_usuario(pieza, modo, c):
    p = PIEZAS[pieza]
    exe = PROGRAMAS / p["exe"]
    c.archivo(exe)
    copiar(p["exe"], exe)
    acceso = INICIO / f"{p['nombre']} (Suite Rust).lnk"
    c.archivo(acceso)
    acceso_directo(acceso, exe, exe)
    if "tipos" in p:
        _registrar_tipos(c, pieza, exe, modo == "reemplazar")
    if pieza == "explorador" and modo == "reemplazar":
        _reemplazar_explorador(c, exe)
    if pieza == "calculadora" and modo == "reemplazar":
        _reemplazar_tecla_calculadora(c, exe)


# ---------- Administrador de tareas (necesita administrador) ----------

def es_administrador():
    return bool(ctypes.windll.shell32.IsUserAnAdmin())


def usuario_actual():
    b, largo = ctypes.create_unicode_buffer(512), wintypes.ULONG(512)
    ctypes.windll.secur32.GetUserNameExW(2, b, ctypes.byref(largo))  # EQUIPO\usuario
    return b.value


def xml_de_tarea(usuario, exe):
    return f"""<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Abre el Administrador de tareas de Suite Rust sin preguntar.</Description></RegistrationInfo>
  <Principals><Principal id="Author"><UserId>{escape(usuario)}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{escape(str(exe))}</Command></Exec></Actions>
</Task>
"""


def _schtasks(*args):
    r = subprocess.run([str(SYSTEM32 / "schtasks.exe"), *args],
                       creationflags=SIN_VENTANA, capture_output=True)
    return r.returncode, r.stderr.decode("oem", "replace").strip()


def _crear_tarea(usuario):
    # El XML va en la carpeta de Archivos de programa: en una temporal, otro programa podría cambiarlo
    # antes de que se registre y colar el suyo con permisos.
    xml = ARCHIVOS / "tarea.xml"
    xml.write_text(xml_de_tarea(usuario, ARCHIVOS / "tareas.exe"), encoding="utf-16")
    if PRUEBA:
        return
    try:
        codigo, error = _schtasks("/create", "/tn", TAREA, "/xml", str(xml), "/f")
        if codigo:
            raise Fallo(f"No se pudo crear la tarea programada: {error}", 3)
    finally:
        xml.unlink(missing_ok=True)


def _debugger_nuestro():
    return f'"{ARCHIVOS / "lanzador.exe"}"'


def _poner_ifeo():
    actual = leer("HKLM", IFEO, "Debugger")
    if actual is None or actual[0] != _debugger_nuestro():
        poner("HKLM", MARCA_HKLM, "HabiaClave", int(existe_clave("HKLM", IFEO)), winreg.REG_DWORD)
        if actual is None:
            borrar_valor("HKLM", MARCA_HKLM, "DebuggerAnterior")
        else:
            poner("HKLM", MARCA_HKLM, "DebuggerAnterior", actual[0], actual[1])
    poner("HKLM", IFEO, "Debugger", _debugger_nuestro())


def _sacar_ifeo():
    actual = leer("HKLM", IFEO, "Debugger")
    if actual is None or actual[0] != _debugger_nuestro():
        return  # no es el nuestro: no se toca
    antes = leer("HKLM", MARCA_HKLM, "DebuggerAnterior")
    if antes is not None:
        poner("HKLM", IFEO, "Debugger", *antes)
        return
    borrar_valor("HKLM", IFEO, "Debugger")
    habia = leer("HKLM", MARCA_HKLM, "HabiaClave")
    if habia is not None and not habia[0]:
        borrar_si_vacia("HKLM", IFEO)


def _en_uso(ruta):
    try:
        with open(ruta, "ab"):
            return False
    except FileNotFoundError:
        return False
    except PermissionError:
        return True


def _comprobar_cerrado():
    if any(_en_uso(ARCHIVOS / n) for n in ("tareas.exe", "lanzador.exe")):
        raise Fallo(MENSAJES[2], 2)


def admin_instalar_tareas(modo, usuario):
    if modo not in ("aparte", "reemplazar"):
        raise Fallo("Pedido desconocido.")
    _comprobar_cerrado()
    try:
        for nombre in ("tareas.exe", "lanzador.exe"):
            copiar(nombre, ARCHIVOS / nombre)
        _crear_tarea(usuario)
        if modo == "reemplazar":
            _poner_ifeo()
        else:
            _sacar_ifeo()
        poner("HKLM", MARCA_HKLM, "Modo", modo)
    except Exception:
        # A medias no queda.
        admin_quitar_tareas()
        raise


def admin_quitar_tareas():
    _comprobar_cerrado()
    # Primero el reemplazo: mientras esté, el de Windows no se puede abrir.
    _sacar_ifeo()
    if not PRUEBA:
        _schtasks("/delete", "/tn", TAREA, "/f")
    for nombre in ("tareas.exe", "lanzador.exe", "tarea.xml"):
        (ARCHIVOS / nombre).unlink(missing_ok=True)
    if ARCHIVOS.exists() and not any(ARCHIVOS.iterdir()):
        ARCHIVOS.rmdir()
    borrar_arbol("HKLM", MARCA_HKLM)


class _Ejecucion(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.DWORD), ("fMask", wintypes.ULONG), ("hwnd", wintypes.HWND), ("lpVerb", wintypes.LPCWSTR),
                ("lpFile", wintypes.LPCWSTR), ("lpParameters", wintypes.LPCWSTR), ("lpDirectory", wintypes.LPCWSTR),
                ("nShow", ctypes.c_int), ("hInstApp", wintypes.HINSTANCE), ("lpIDList", ctypes.c_void_p),
                ("lpClass", wintypes.LPCWSTR), ("hkeyClass", wintypes.HKEY), ("dwHotKey", wintypes.DWORD),
                ("hIcon", wintypes.HANDLE), ("hProcess", wintypes.HANDLE)]


def como_administrador(args, verbo="runas"):
    """Vuelve a abrir este programa con permisos (una sola pregunta de Windows) y espera.
    Las pruebas usan verbo "open", que hace lo mismo sin pedirlos."""
    propio = [] if CONGELADO else [str(AQUI / "instalador.py")]
    # El hijo se descomprime aparte, sin heredar la carpeta temporal de este.
    os.environ["PYINSTALLER_RESET_ENVIRONMENT"] = "1"
    ctypes.windll.ole32.CoInitialize(None)  # ShellExecuteEx lo pide, y esto corre en un hilo de la interfaz
    datos = _Ejecucion(cbSize=ctypes.sizeof(_Ejecucion), fMask=0x40, hwnd=ctypes.windll.user32.GetForegroundWindow(),
                       lpVerb=verbo, lpFile=sys.executable, lpParameters=subprocess.list2cmdline(propio + args), nShow=0)
    if not ctypes.windll.shell32.ShellExecuteExW(ctypes.byref(datos)):
        raise Fallo("Sin el permiso de administrador no se puede.")
    k = ctypes.windll.kernel32
    proceso = wintypes.HANDLE(datos.hProcess)
    k.WaitForSingleObject(proceso, wintypes.DWORD(0xFFFFFFFF))
    codigo = wintypes.DWORD()
    k.GetExitCodeProcess(proceso, ctypes.byref(codigo))
    k.CloseHandle(proceso)
    if codigo.value:
        raise Fallo(MENSAJES.get(codigo.value, MENSAJES[1]), codigo.value)


def _con_permisos(accion, modo=None):
    if not (PRUEBA or es_administrador()):
        como_administrador(["--admin", accion] + ([modo, "--usuario", usuario_actual()] if modo else []))
    elif accion == "instalar-tareas":
        admin_instalar_tareas(modo, usuario_actual())
    else:
        admin_quitar_tareas()


# ---------- lo que usa la interfaz ----------

def estado():
    """{pieza: modo instalado o None}."""
    diario = leer_diario()
    r = {p: diario.get(p, {}).get("modo") for p in PIEZAS}
    modo = leer("HKLM", MARCA_HKLM, "Modo")
    r["tareas"] = modo[0] if modo else None
    return r


def _comprobar_libre(pieza):
    """Antes de tocar nada: una app abierta no se puede reemplazar ni borrar."""
    if _en_uso(PROGRAMAS / PIEZAS[pieza]["exe"]):
        raise Fallo(f"Cerrá {PIEZAS[pieza]['nombre']} de Suite Rust y probá de nuevo.", 2)


def _olvidar(pieza):
    """Deshace lo anotado de una pieza y la saca del diario."""
    diario = leer_diario()
    Cambios(diario.get(pieza, {}).get("cambios")).deshacer()
    diario.pop(pieza, None)
    guardar_diario(diario)


def _anotar(pieza, modo, cambios):
    diario = leer_diario()
    diario[pieza] = {"modo": modo, "cambios": cambios.lista}
    guardar_diario(diario)


def _instalar_tareas(modo):
    try:
        _con_permisos("instalar-tareas", modo)
    except Fallo:
        # La parte con permisos se deshace sola; si no quedó instalada, se saca el acceso directo.
        if not estado()["tareas"]:
            _olvidar("tareas")
        raise
    _olvidar("tareas")
    c = Cambios()
    acceso = INICIO / "Administrador de tareas (Suite Rust).lnk"
    c.archivo(acceso)
    try:
        acceso_directo(acceso, ARCHIVOS / "lanzador.exe", ARCHIVOS / "tareas.exe")
    finally:
        _anotar("tareas", modo, c)


def instalar(pieza, modo):
    if pieza not in PIEZAS or modo not in ("aparte", "reemplazar") or (modo == "reemplazar" and "reemplazo" not in PIEZAS[pieza]):
        raise Fallo("Pedido desconocido.")
    if pieza == "tareas":
        _instalar_tareas(modo)
    else:
        _comprobar_libre(pieza)
        _olvidar(pieza)  # reinstalar o cambiar de modo: primero se vuelve atrás
        c = Cambios()
        try:
            _instalar_usuario(pieza, modo, c)
        except Exception:
            # A medias no queda: se deshace lo que se haya llegado a hacer.
            c.deshacer()
            if not any(estado().values()):
                _quitar_desinstalador()
            raise
        _anotar(pieza, modo, c)
    _registrar_desinstalador()
    _avisar_a_windows()


def quitar(pieza):
    if pieza not in PIEZAS:
        raise Fallo("Pedido desconocido.")
    if pieza == "tareas":
        if estado()["tareas"]:
            _con_permisos("quitar-tareas")
    else:
        _comprobar_libre(pieza)
    _olvidar(pieza)
    if not any(estado().values()):
        _quitar_desinstalador()
    _avisar_a_windows()


def elige_tipos(pieza):
    """Si para reemplazar la de Windows hay que elegirla en Configuración."""
    return "tipos" in PIEZAS[pieza] and "reemplazo" in PIEZAS[pieza]


def abrir_predeterminadas(pieza):
    """La página de Configuración donde la persona elige la app para cada tipo."""
    if not PRUEBA and elige_tipos(pieza):
        os.startfile("ms-settings:defaultapps?registeredAppUser=" + nombre_registrado(pieza).replace(" ", "%20"))


_borrar_al_salir = False


def _registrar_desinstalador():
    """La entrada de "Aplicaciones instaladas", con una copia del instalador para quitar todo."""
    global _borrar_al_salir
    _borrar_al_salir = False
    if not CONGELADO:
        return
    copia = PROGRAMAS / "instalador.exe"
    if Path(sys.executable).resolve() != copia.resolve():
        try:
            copia.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(sys.executable, copia)
        except OSError:
            if not copia.exists():  # si hay una de antes (abierta), sirve igual
                return
    for nombre, dato, tipo in (("DisplayName", "Suite Rust", winreg.REG_SZ), ("UninstallString", f'"{copia}" --desinstalar', winreg.REG_SZ),
                               ("DisplayIcon", f"{copia},0", winreg.REG_SZ), ("InstallLocation", str(PROGRAMAS), winreg.REG_SZ),
                               ("NoModify", 1, winreg.REG_DWORD), ("NoRepair", 1, winreg.REG_DWORD)):
        poner("HKCU", DESINSTALAR, nombre, dato, tipo)


def _quitar_desinstalador():
    global _borrar_al_salir
    borrar_arbol("HKCU", DESINSTALAR)
    copia = PROGRAMAS / "instalador.exe"
    if not copia.exists():
        return
    if CONGELADO and Path(sys.executable).resolve() == copia.resolve():
        _borrar_al_salir = True  # no puede borrarse mientras corre
        return
    try:
        copia.unlink()
        if not any(PROGRAMAS.iterdir()):
            PROGRAMAS.rmdir()
    except OSError:
        pass  # otra ventana del desinstalador abierta: queda el archivo, sin entrada


def al_salir():
    """Cuando la que está abierta es la copia del desinstalador, la borra una consola al cerrarse."""
    if not _borrar_al_salir:
        return
    cmd, ping, copia = SYSTEM32 / "cmd.exe", SYSTEM32 / "ping.exe", PROGRAMAS / "instalador.exe"
    # Con /s se quitan solo las comillas de afuera; el ping hace de espera.
    subprocess.Popen(f'"{cmd}" /s /c ""{ping}" -n 6 127.0.0.1 >nul & del /q "{copia}" & rmdir "{PROGRAMAS}""',
                     cwd=str(SYSTEM32), creationflags=SIN_VENTANA)
