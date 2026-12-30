# Suite Rust para Windows 11 (nombre pendiente)

## Qué es
Explorador de archivos, visor de fotos y vídeos, reproductor de música y administrador de tareas,
escritos en Rust, con la estética de Windows 11 y todas las funciones de los originales.
Código propio (no se copia de WinRust), nombre y logo propios, público en GitHub.

## Instalador
- Escrito en Python (.py), interfaz de cristal al estilo de Apple. Para el público se entrega como .exe
  generado de ese .py, porque sin Python instalado un .py no arranca.
- Elegir: todas las piezas, una sola o las que se quieran.
- Comparativa original contra versión Rust. Solo cifras medidas; lo no medido se muestra como "sin medir".
- Por cada pieza, dos modos: instalar como app aparte, o reemplazar la original.
- Siempre se puede volver a la original.

## Cómo se reemplaza (reversible, guardando el valor anterior)
| Pieza | Mecanismo | Permisos |
|---|---|---|
| Administrador de tareas | clave IFEO `Debugger` de taskmgr.exe | administrador |
| Explorador | apertura de carpetas y Win+E (HKCU); escritorio y barra siguen siendo de Windows | usuario |
| Fotos / Música | registrar la app; Windows exige que el usuario la elija como predeterminada en Configuración | usuario |

## Fases
0. Medir apps de Windows, inventario de funciones, tres prototipos y elegir interfaz. **Hecha**
1. Administrador de tareas (crea el kit de diseño común).
2. Visor de fotos y vídeos (códecs de Windows / Media Foundation).
3. Reproductor de música (mismo motor).
4. Explorador (copiar/borrar/mover con IFileOperation de Windows).
5. Instalador, reemplazo y publicación.

## Criterio de "terminado"
- Diseño 100% igual al original: cada pantalla se compara superpuesta con una captura de la original.
- Todas las funciones de `fase0/INVENTARIO.md`, muy optimizado, en Rust.

## Fase 0: resultados (2026-12-29)
Memoria privada, mediana de 3, prototipos de UNA pantalla con lista de procesos:

| Interfaz | MB |
|---|---|
| Direct2D propio, por software | 5,5 |
| Slint, por software | 6,9 |
| Direct2D propio, GPU | 14 |
| WinUI 3 (windows-reactor) | 34,7 |
| Slint, GPU | 46,5 |
| Administrador de tareas de Windows (completo, 1 medida) | 114,6 (otra vez: 84) |

No es comparable todavía: el original tiene muchas más funciones.
**Elegido:** dibujo propio con Direct2D (control de cada píxel y menos memoria). Slint no se ve igual.
### Capturas de referencia (`fase0/capturas/originales`, solo locales)
Hechas (94): Administrador (40 numeradas + 8 del usuario), Explorador (21), Fotos (11), Reproductor (14).
Cada una tiene un `.json` con posición y tamaño de cada control, salvo las 8 del usuario, el menú
clásico (no incluye sus elementos) y el minirreproductor.
Para repetirlas: `fase0/repetir.ps1` (más `-App explorador-menu` para los menús contextual y clásico) y
`fase0/capturar-admin.ps1` como administrador (pedir permiso al usuario; el Administrador de tareas
siempre corre elevado).
Pendiente: el tema contrario (claro/oscuro) de cada app (cambiar el tema de Windows: preguntar antes).

## Fase 1: administrador de tareas (en curso)
Código: `kit/` (ventana con Mica, dibujo, menú, cuadro de texto) y `tareas/` (la app). `cargo build --release`.
Se compara superpuesto contra `capturas/originales/administrador`. Para probar y capturar sin tocar el ratón:
`herramientas/manejar.ps1` (con `tareas.exe --max`); para superponer: `herramientas/superponer.py`.

- **Procesos: hecho.** Grupos, árbol, iconos y nombres, mapa de calor, orden, búsqueda (nombre, editor, PID),
  menú contextual, finalizar, modo de eficiencia, volcado, abrir ubicación, buscar, propiedades, ejecutar tarea.
- Falta en Procesos: red por proceso (pide administrador; muestra "—"), submenú "Valores del recurso",
  columnas opcionales (clic derecho en la cabecera), "Ir a detalles", "Vista" en "...", tema oscuro.
- **Rendimiento: hecho.** CPU, memoria, discos, red y las dos GPU, gráficas de 60 s, lista con
  desplazamiento, flechas, "Copiar" y "Abrir el Monitor de recursos". Capturas superpuestas: marcos y
  textos fijos en el mismo sitio (diferencias de 1-2 px en el ancho de algunos textos).
- Falta en Rendimiento: clic derecho sobre las gráficas (vista de resumen, procesadores lógicos, tiempos
  del kernel), elegir el motor de cada gráfica de GPU, discos conectados con la app ya abierta, y en
  ventana chica la ficha de la GPU queda cortada. Sin probar: "Copiar" (pisa el portapapeles), abrir el
  Monitor de recursos (pide permisos) y una red por cable.
- Falta: Detalles, Servicios, Usuarios, Arranque, Historial, Configuración.
- Sin decidir: si la app pide permisos de administrador al abrirse, como la original (sin eso no hay red
  por proceso ni Historial).

Medido (2026-12-30, maximizada 1920x1080, dibujo por software): Procesos 17,1 MB de memoria privada y
7,8 ms de CPU por segundo; Rendimiento 22,7 MB y 10,9 ms (el original: 84-115 MB). Ejecutable de 588 KB.
`TAREAS_GPU=1` dibuja con la tarjeta: más memoria (21 MB medidos antes de quitar hilos) y algo menos de CPU.

## Reglas
- Git: el autor de los commits es el usuario, sin coautores ni firmas de herramientas.
- No incluir iconos ni fuentes de Microsoft en el repositorio: usar los del PC en tiempo de ejecución.
- Sin actualizaciones silenciosas como SYSTEM. Sin tocar Defender.
