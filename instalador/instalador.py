"""Instalador de Suite Rust.

Uso: instalador.py [--desinstalar]. Con --admin es el proceso con permisos que abre acciones.py.
"""
import base64
import json
import sys
from pathlib import Path

import acciones

# Donde quedan la página, las cifras y los iconos: dentro del .exe o en el repositorio.
RECURSOS = Path(sys._MEIPASS) if acciones.CONGELADO else acciones.AQUI


def con_permisos(args):
    """Lo único que corre elevado: dos órdenes fijas; el resultado es el código de salida."""
    # Con permisos no hay modo de prueba: una variable de entorno no puede cambiar dónde se instala.
    if acciones.PRUEBA and acciones.es_administrador():
        return 1
    try:
        if len(args) == 4 and args[0] == "instalar-tareas" and args[2] == "--usuario":
            acciones.admin_instalar_tareas(args[1], args[3])
        elif args == ["quitar-tareas"]:
            acciones.admin_quitar_tareas()
        else:
            return 1
    except acciones.Fallo as e:
        return e.codigo
    except Exception:  # noqa: BLE001 - quien llamó solo recibe el código
        return 1
    return 0


def _icono(pieza):
    ruta = RECURSOS / "iconos" / pieza / "app.ico" if acciones.CONGELADO else acciones.AQUI.parent / pieza / "app.ico"
    return "data:image/x-icon;base64," + base64.b64encode(ruta.read_bytes()).decode()


class Api:
    """Lo que la página puede pedir."""

    def __init__(self, desinstalar):
        self._desinstalar = desinstalar

    def datos(self):
        c = json.loads((RECURSOS / "comparativa.json").read_text(encoding="utf-8-sig"))
        piezas = [{"id": i, "nombre": p["nombre"], "reemplazo": p.get("reemplazo"), "nota": p.get("nota"), "elegir": acciones.elige_tipos(i),
                   "icono": _icono(i), "comparativa": c["piezas"].get(i, {})} for i, p in acciones.PIEZAS.items()]
        fecha = "/".join(reversed(c["fecha"].split("-")))
        return {"piezas": piezas, "estado": acciones.estado(), "fecha": fecha, "equipo": c["equipo"], "desinstalar": self._desinstalar}

    def _hacer(self, accion, *args):
        error = None
        try:
            accion(*args)
        except acciones.Fallo as e:
            error = str(e)
        except Exception as e:  # noqa: BLE001 - se muestra en la tarjeta
            error = f"No se pudo: {e}"
        return {"estado": acciones.estado(), "error": error}

    def instalar(self, pieza, modo):
        return self._hacer(acciones.instalar, pieza, modo)

    def quitar(self, pieza):
        return self._hacer(acciones.quitar, pieza)

    def predeterminadas(self, pieza):
        acciones.abrir_predeterminadas(pieza)


def principal():
    args = sys.argv[1:]
    if args[:1] == ["--admin"]:
        return con_permisos(args[1:])
    import webview  # solo la interfaz lo necesita

    webview.create_window("Instalador de Suite Rust", html=(RECURSOS / "ui.html").read_text(encoding="utf-8"),
                          js_api=Api("--desinstalar" in args), width=1180, height=800, min_size=(760, 600), background_color="#eceef5")
    webview.start()
    acciones.al_salir()
    return 0


if __name__ == "__main__":
    sys.exit(principal())
