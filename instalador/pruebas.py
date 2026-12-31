"""Pruebas de instalar y quitar en modo aislado: nada toca el sistema (ver acciones.py).
Uso: python instalador/pruebas.py (con las apps ya compiladas)."""
import ctypes
import os
import shutil
import subprocess
import sys
import tempfile
import time
import winreg
import xml.etree.ElementTree as ET
from ctypes import wintypes
from pathlib import Path

CARPETA = tempfile.mkdtemp(prefix="suite-instalador-")
os.environ["SUITE_INSTALADOR_PRUEBA"] = CARPETA
sys.path.insert(0, str(Path(__file__).resolve().parent))
import acciones as a  # noqa: E402

RAIZ = r"Software\SuiteRust\PruebaInstalador"
SHELL = r"Software\Classes\Directory\shell"


def volcado(clave=RAIZ):
    """Todo lo que hay bajo la clave de prueba: {clave: {nombre: valor}}."""
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, clave) as k:
            hijas, valores, _ = winreg.QueryInfoKey(k)
            r = {clave: {n: d for n, d, _ in (winreg.EnumValue(k, i) for i in range(valores))}}
            for h in [winreg.EnumKey(k, i) for i in range(hijas)]:
                r.update(volcado(rf"{clave}\{h}"))
            return r
    except FileNotFoundError:
        return {}


def archivos():
    return sorted(str(p.relative_to(CARPETA)) for p in Path(CARPETA).rglob("*") if p.is_file())


def limpiar_registro():
    a_borrar = sorted(volcado(), key=len, reverse=True)
    for clave in a_borrar:
        winreg.DeleteKey(winreg.HKEY_CURRENT_USER, clave)


def instalar_todo():
    a.instalar("explorador", "reemplazar")
    a.instalar("fotos", "reemplazar")
    a.instalar("reproductor", "aparte")
    a.instalar("tareas", "reemplazar")
    a.instalar("bloc", "reemplazar")
    a.instalar("calculadora", "reemplazar")
    for pieza in ("recortes", "paint", "configuracion"):
        a.instalar(pieza, "aparte")


def quitar_todo():
    for pieza in a.PIEZAS:
        a.quitar(pieza)


def con_valores_previos():
    a.poner("HKCU", SHELL, "", "cmd")
    a.poner("HKCU", r"Software\Classes\.jpg\OpenWithProgids", "Otro.Visor", b"", winreg.REG_NONE)
    a.poner("HKLM", a.IFEO, "Debugger", r'"C:\Otro\procexp.exe"')
    a.poner("HKCU", a.TECLA_CALCULADORA, "Association", ".calc")  # la tecla ya personalizada
    antes = volcado()

    instalar_todo()
    esperado = dict.fromkeys(a.PIEZAS, "aparte") | dict.fromkeys(("tareas", "fotos", "explorador", "bloc", "calculadora"), "reemplazar")
    assert a.estado() == esperado, a.estado()
    assert a.leer("HKCU", a.TECLA_CALCULADORA, "ShellExecute")[0].strip('"') == str(a.PROGRAMAS / "calculadora.exe")
    assert a.leer("HKCU", a.TECLA_CALCULADORA, "Association") is None
    assert a.leer("HKCU", r"Software\RegisteredApplications", "SuiteRust Bloc de notas")
    # Paint aparece en "Abrir con", sin proponerse como predeterminado.
    assert a.leer("HKCU", r"Software\Classes\.png\OpenWithProgids", "SuiteRust.Paint")
    assert a.leer("HKCU", r"Software\RegisteredApplications", "SuiteRust Paint") is None
    exe = a.PROGRAMAS / "explorador.exe"
    assert a.leer("HKCU", SHELL, "")[0] == "suiterust"
    assert a.leer("HKCU", rf"{SHELL}\suiterust\command", "")[0] == f'"{exe}" "%1"'
    assert a.leer("HKCU", a.WIN_E, "DelegateExecute")[0] == ""
    assert a.leer("HKLM", a.IFEO, "Debugger")[0] == f'"{a.ARCHIVOS / "lanzador.exe"}"'
    assert a.leer("HKCU", r"Software\RegisteredApplications", "SuiteRust Fotos")
    # "Aparte" registra la app para "Abrir con" pero no la propone como predeterminada.
    assert a.leer("HKCU", r"Software\RegisteredApplications", "SuiteRust Reproductor multimedia") is None
    assert a.leer("HKCU", r"Software\Classes\.mp3\OpenWithProgids", "SuiteRust.Reproductor")
    for p in (a.PROGRAMAS / "fotos.exe", a.PROGRAMAS / "reproductor.exe", exe, a.ARCHIVOS / "tareas.exe", a.ARCHIVOS / "lanzador.exe"):
        assert p.is_file(), p
    assert len(list(a.INICIO.glob("*.lnk"))) == len(a.PIEZAS), list(a.INICIO.glob("*.lnk"))
    tarea = ET.fromstring((a.ARCHIVOS / "tarea.xml").read_bytes())
    ns = "{http://schemas.microsoft.com/windows/2004/02/mit/task}"
    assert tarea.find(f".//{ns}RunLevel").text == "HighestAvailable"
    assert tarea.find(f".//{ns}Command").text == str(a.ARCHIVOS / "tareas.exe")

    # Reinstalar y cambiar de modo no acumula ni pierde lo anterior.
    a.instalar("fotos", "reemplazar")
    a.instalar("fotos", "aparte")
    assert a.leer("HKCU", r"Software\RegisteredApplications", "SuiteRust Fotos") is None
    a.instalar("tareas", "aparte")
    assert a.leer("HKLM", a.IFEO, "Debugger")[0] == r'"C:\Otro\procexp.exe"'
    a.instalar("tareas", "reemplazar")
    a.instalar("explorador", "aparte")
    assert a.leer("HKCU", SHELL, "")[0] == "cmd"
    a.instalar("explorador", "reemplazar")

    quitar_todo()
    assert volcado() == antes, set(volcado()) ^ set(antes)
    assert archivos() == [], archivos()
    assert a.estado() == dict.fromkeys(a.PIEZAS)


def sin_nada_previo():
    limpiar_registro()
    instalar_todo()
    quitar_todo()
    assert [c for c in volcado() if c != RAIZ and volcado()[c]] == [], volcado()
    assert not any(c.endswith(r"taskmgr.exe") for c in volcado()), "quedó la clave de taskmgr.exe"
    assert archivos() == [], archivos()


def con_la_app_abierta():
    """Si el ejecutable está en uso no se toca nada."""
    a.instalar("fotos", "reemplazar")
    antes, disco = volcado(), archivos()
    crear = ctypes.windll.kernel32.CreateFileW
    crear.restype = wintypes.HANDLE
    # Sin compartir: como un ejecutable abierto, nadie puede escribirlo.
    tomado = crear(str(a.PROGRAMAS / "fotos.exe"), 0x80000000, 0, None, 3, 0, None)
    try:
        for accion in (lambda: a.instalar("fotos", "aparte"), lambda: a.quitar("fotos")):
            try:
                accion()
                raise AssertionError("no avisó que estaba abierta")
            except a.Fallo as e:
                assert "Cerrá" in str(e), e
            assert volcado() == antes and archivos() == disco
    finally:
        ctypes.windll.kernel32.CloseHandle(wintypes.HANDLE(tomado))
    a.quitar("fotos")


def respeta_cambios_ajenos():
    """Si otro programa cambió un ajuste después de instalar, quitar no lo pisa."""
    a.instalar("explorador", "reemplazar")
    a.poner("HKCU", SHELL, "", "files")
    a.quitar("explorador")
    assert a.leer("HKCU", SHELL, "")[0] == "files"
    assert not a.existe_clave("HKCU", rf"{SHELL}\suiterust")
    limpiar_registro()


def llamada_con_permisos():
    """El mismo recorrido que con UAC (otro proceso, argumentos, código de salida) con el verbo "open"."""
    a.como_administrador(["--admin", "instalar-tareas", "reemplazar", "--usuario", a.usuario_actual()], "open")
    assert a.estado()["tareas"] == "reemplazar"
    assert (a.ARCHIVOS / "tareas.exe").is_file()
    a.como_administrador(["--admin", "quitar-tareas"], "open")
    assert a.estado()["tareas"] is None and archivos() == [], archivos()
    for pedido in (["--admin", "otra-cosa"], ["--admin", "instalar-tareas", "x", "--usuario", "y"]):
        try:
            a.como_administrador(pedido, "open")
            raise AssertionError("aceptó un pedido raro")
        except a.Fallo as e:
            assert e.codigo == 1, e.codigo


def tarea_valida():
    """El Programador de tareas entiende el XML. NewTask solo lo lee: no registra nada."""
    xml = Path(CARPETA) / "tarea.xml"
    xml.write_text(a.xml_de_tarea(a.usuario_actual(), a._archivos_de_programa() / "SuiteRust" / "tareas.exe"), encoding="utf-16")
    orden = ("$s = New-Object -ComObject Schedule.Service; $s.Connect(); $d = $s.NewTask(0); "
             "$d.XmlText = [IO.File]::ReadAllText($env:SR_XML); \"$($d.Principal.RunLevel) $($d.Actions.Item(1).Path)\"")
    r = subprocess.run(["powershell", "-NoProfile", "-Command", orden], env=dict(os.environ, SR_XML=str(xml)), capture_output=True)
    xml.unlink()
    salida = r.stdout.decode("oem", "replace").strip()
    assert salida.startswith("1 ") and salida.endswith("tareas.exe"), salida + r.stderr.decode("oem", "replace")
    assert a._archivos_de_programa() == Path(os.environ["ProgramW6432"])
    lanzador = (Path(__file__).resolve().parent.parent / "lanzador" / "src" / "main.rs").read_text(encoding="utf-8")
    assert f'"{a.TAREA}"' in lanzador, "el lanzador busca otra tarea"


def borra_su_copia():
    copia = a.PROGRAMAS / "instalador.exe"
    copia.parent.mkdir(parents=True, exist_ok=True)
    copia.write_bytes(b"x")
    a._borrar_al_salir = True
    a.al_salir()
    a._borrar_al_salir = False
    for _ in range(40):
        if not a.PROGRAMAS.exists():
            return
        time.sleep(0.5)
    raise AssertionError("no borró la copia")


def pedidos_raros():
    for accion in (lambda: a.instalar("fotos", "x"), lambda: a.instalar("otra", "aparte"), lambda: a.quitar("otra"),
                   lambda: a.instalar("recortes", "reemplazar")):
        try:
            accion()
            raise AssertionError("aceptó un pedido raro")
        except a.Fallo:
            pass


if __name__ == "__main__":
    assert not volcado(), "ya hay una clave de prueba: borrala antes"
    fallos = 0
    try:
        for prueba in (con_valores_previos, sin_nada_previo, con_la_app_abierta, respeta_cambios_ajenos, llamada_con_permisos,
                       tarea_valida, borra_su_copia, pedidos_raros):
            try:
                prueba()
                print("bien:", prueba.__name__)
            except Exception as e:  # noqa: BLE001 - se informa y sigue
                import traceback

                traceback.print_exc()
                print("MAL:", prueba.__name__, e)
                fallos += 1
    finally:
        limpiar_registro()
        shutil.rmtree(CARPETA, ignore_errors=True)
    sys.exit(fallos)
