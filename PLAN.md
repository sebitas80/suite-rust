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
- Administrador de tareas: para que Windows no pregunte al abrirlo, crear una tarea programada con
  privilegios altos, con el ejecutable en Archivos de programa, y abrirla desde un lanzador sin permisos.

## Cómo se reemplaza (reversible, guardando el valor anterior)
| Pieza | Mecanismo | Permisos |
|---|---|---|
| Administrador de tareas | clave IFEO `Debugger` de taskmgr.exe | administrador |
| Explorador | apertura de carpetas y la acción de Win+E (HKCU; hay versiones de Windows que no la respetan); escritorio y barra siguen siendo de Windows | usuario |
| Fotos / Música | registrar la app; Windows exige que el usuario la elija como predeterminada en Configuración | usuario |

## Fases
0. Medir apps de Windows, inventario de funciones, tres prototipos y elegir interfaz. **Hecha**
1. Administrador de tareas (crea el kit de diseño común).
2. Visor de fotos y vídeos (códecs de Windows / Media Foundation).
3. Reproductor de música (mismo motor).
4. Explorador (copiar/borrar/mover con IFileOperation de Windows).
5. Instalador, reemplazo y publicación.

**Orden desde 2026-12-30:** primero que existan todas las apps, después el detalle.
Visor, reproductor, explorador, pestañas que faltan del Administrador e instalador. **Ya existen todas
(2026-12-30): sigue el detalle** (las listas "Falta" y "Sin probar" de cada fase).

## Criterio de "terminado"
- Diseño 100% igual al original: cada pantalla se compara superpuesta con una captura de la original.
- Todas las funciones de `docs/INVENTARIO.md`, muy optimizado, en Rust.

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
Los scripts que las repiten son locales, como las capturas; las del Administrador de tareas piden permisos
de administrador (siempre corre elevado).
Pendiente: el tema contrario (claro/oscuro) de cada app.

## Fase 1: administrador de tareas (primera versión completa, 2026-12-30)
Código: `kit/` (ventana con Mica, dibujo, menú, cuadro de texto) y `tareas/` (la app). `cargo build --release`.
Se compara superpuesto contra `capturas/originales/administrador`. Para probar y capturar sin tocar el ratón:
`herramientas/manejar.ps1` (con `tareas.exe --max`); para superponer: `herramientas/superponer.py`.

- **Procesos: hecho.** Grupos, árbol, iconos y nombres, mapa de calor, orden, búsqueda (nombre, editor, PID),
  menú contextual, finalizar, modo de eficiencia, volcado, abrir ubicación, buscar, propiedades, red por
  proceso y cuadro "Crear nueva tarea" propio (`nueva.rs` y `app.rc`, con la casilla de administrador).
  En las filas de ventana: cambiar a, traer al frente, minimizar y maximizar (probado minimizar).
- Falta en Procesos: submenú "Valores del recurso", columnas opcionales (clic derecho en la cabecera),
  "Vista" en "...".
- **Permisos como el original**: pide administrador al abrirse
  (`highestAvailable`) y activa SeDebugPrivilege. La red por proceso sale de ETW (sin contar 127.x ni
  ::1). Lo que se abre sin la casilla se le pide a Explorer para que no herede los permisos; con
  Explorer cerrado solo se puede abrir `explorer` sin ellos. Una sola instancia abierta.
- Probado como administrador (2026-12-30): una descarga a 1 MB/s marca 8,3-8,7 Mbps; sin la casilla
  abre como usuario normal y con ella como administrador; un nombre inexistente avisa; al cerrar no
  queda la sesión ETW y, si la app se mata, la siguiente la recupera. Sin probar: finalizar procesos
  del sistema, el cuadro con Explorer cerrado, "Buscar en línea" y "Abrir ubicación" con permisos.
  `herramientas/manejar.ps1` abre la app sin elevar; para probar como administrador hay que correrlo
  desde un PowerShell elevado.
- **Pendiente, columna Disco:** suma toda la entrada y salida (la descarga, sin guardar nada, marcó
  1,0 MB/s). Se probó `NtQuerySystemInformation` 148 (contadores de disco) y se quitó: los nombres
  llegan como rutas `\Device\...` y el disco daba 0 hasta escribiendo. Antes de tocarlo, comparar qué
  marca el original en el mismo caso.
- Con permisos gasta 12-20 ms de CPU por segundo en Procesos (sin ellos, 7,8) y 19 MB; sin investigar.
- **Rendimiento: hecho.** CPU, memoria, discos, red y las dos GPU, gráficas de 60 s, lista con
  desplazamiento, flechas, "Copiar" y "Abrir el Monitor de recursos". Capturas superpuestas: marcos y
  textos fijos en el mismo sitio (diferencias de 1-2 px en el ancho de algunos textos).
- Falta en Rendimiento: clic derecho sobre las gráficas (vista de resumen, procesadores lógicos, tiempos
  del kernel), elegir el motor de cada gráfica de GPU, discos conectados con la app ya abierta, y en
  ventana chica la ficha de la GPU queda cortada. Sin probar: "Copiar" (pisa el portapapeles), abrir el
  Monitor de recursos (pide permisos) y una red por cable.
- **Detalles: hecho** (2026-12-30). Lista clásica propia (`lista.rs`, la comparte con Servicios), con las
  filas y los textos en los mismos píxeles que la original; 40 columnas a elegir, ordenar, ensanchar,
  ajustar, ocultar y desplazar de lado (se guardan en `HKCU\Software\SuiteRust`); saltar escribiendo y
  búsqueda; menú contextual (finalizar, árbol, eficiencia, prioridad, afinidad, cadena de espera,
  virtualización de UAC, volcado, ubicación, buscar, propiedades, ir a servicios).
- **Servicios: hecho** (2026-12-30). Lista, iniciar, detener y reiniciar (pregunta por los servicios
  dependientes), "Abrir servicios", buscar en línea e "Ir a detalles". Su lista usa letra de 13 px y
  empieza 1 px más arriba que la de Detalles, como en la original.
- Falta en Detalles: columnas "Id. de objeto de trabajo", "Contexto del sistema operativo", "Contexto de
  empresa", "Limitación de energía", las de GPU y la de protección de pila (CET); "Proporcionar
  comentarios" queda deshabilitado.
- Probado sin elevar, sobre un proceso propio: cambiar prioridad y afinidad, y finalizar. Sin probar:
  árbol, eficiencia desde Detalles, cambiar la virtualización, volcado, la cadena de espera de un proceso
  trabado y, en Servicios, "Abrir servicios" y "Buscar en línea".
- Sin elevar, "Nombre de usuario" y "Arquitectura" salen vacíos en procesos del sistema; como
  administrador se ven completos, y reiniciar un servicio (Cola de impresión) funciona (2026-12-30).
- **Usuarios: hecho.** Sesiones con sus programas y, dentro, los procesos de cada uno; desconectar y
  cerrar sesión (con confirmación), administrar cuentas, ordenar y buscar. Sin probar: desconectar,
  cerrar la sesión de otro, varias sesiones a la vez y el nombre de cuenta completo.
- **Aplicaciones de arranque: hecho.** Registro (usuario y máquina), carpeta de Inicio y apps de la
  tienda: las 29 entradas que muestra la original en este PC. Habilitar y deshabilitar como Windows
  (`StartupApproved` y `State`), propiedades, ubicación, buscar, tiempo de BIOS y procesos abiertos. El
  editor queda vacío en programas Win32, como en la original. Sin probar: cambiar una entrada real (solo
  sobre una clave de prueba), las de máquina (piden administrador) y el impacto de inicio, que sale de un
  informe que solo lee un administrador (sin elevar: "No medido").
- **Historial: hecho, con diferencias.** La red es la que registra Windows (hasta 30 días). El tiempo de
  CPU es solo el de los procesos abiertos, más los que se cierran con la app abierta: el histórico de
  Windows está en la base SRUM, sin interfaz documentada. "Notificaciones" queda en "—". "Eliminar
  historial de uso" empieza la cuenta de nuevo sin tocar los datos de Windows.
- **Configuración: hecho.** Tema, página de inicio, velocidad (alta, normal, baja, pausada), primer
  plano, minimizar al usar, ocultar al minimizar (icono junto al reloj), nombre completo, historial de
  todos, preguntar antes de Eficiencia y restablecer. El tema oscuro está en todas las pestañas; los
  cuadros clásicos siguen claros. Falta: las opciones de volcado del kernel (se ven deshabilitadas),
  "Enviar comentarios" y el medidor de CPU en el icono junto al reloj.

Medido (2026-12-30, maximizada 1920x1080, dibujo por software, sin elevar, 20 s por pestaña): memoria
privada de 17,3 MB en Procesos, 21,9 en Rendimiento, 22,2 en Detalles y 18,1 en Servicios (el original:
84-115 MB); 9-11 ms de CPU por segundo (Detalles, 14). Ejecutable de 766 KB. La CPU de Procesos,
alternada con la compilación anterior: 8,8 contra 9,9 ms (mediana de 3).
Con las cuatro pestañas nuevas (2026-12-30, maximizada, sin elevar, 10 s por pestaña): memoria privada
de 16,8 MB en Procesos, 17,8 en Usuarios, 19,2 en Arranque, 19,6 en Historial y 19,9 en Configuración;
9-20 ms de CPU por segundo, 0 en pausa. Ejecutable de 984 KB.
`TAREAS_GPU=1` dibuja con la tarjeta: más memoria (21 MB medidos antes de quitar hilos) y algo menos de CPU.

## Fase 2: visor de fotos y vídeos (primera versión, 2026-12-30)
Código: `fotos/` (y en `kit/`: imágenes, medios, controles, archivos de Windows). Se abre con `fotos.exe [--max] archivo`.

- **Hecho:** abrir los formatos de los códecs de Windows (GIF animado, orientación EXIF), recorrer la
  carpeta (flechas, teclado, tira de miniaturas, botones laterales del ratón), zoom y arrastre, pantalla
  completa, presentación, soltar archivos, información con histograma, renombrar, girar, borrar a la
  Papelera, cambiar tamaño, guardar como, copiar, fondo de pantalla, abrir con, imprimir, compartir.
- **Editar:** recortar con proporciones, enderezar, girar y voltear, luz y color, mejorar solo, filtros,
  quitar manchas, pincel, deshacer/rehacer/revertir/comparar, guardar y guardar como copia.
- **Vídeo:** reproducir, barra, -10/+30 s, volumen, velocidad, repetir, capturar fotograma, pantalla completa.
- **Falta:** recortar vídeo, subtítulos, favoritos, galería y búsqueda, pantalla de configuración, OCR,
  SVG; borrado generativo y desenfoque con IA no se hacen (modelos de Microsoft). "Quitar manchas" es un
  relleno simple, muy por debajo del original.
- **Sin probar:** compartir, imprimir, fondo de pantalla, abrir con, cuadros de abrir y guardar como,
  capturar fotograma, HEIC/RAW.
- Probado en pantalla (maximizada): ver, zoom, tira, información, renombrar, presentación, guardar un
  giro, los arrastres del editor y un vídeo de prueba. Medido: 0 ms de CPU por segundo en reposo,
  69-123 MB de memoria privada con una foto de 3840x2400, ejecutable de 524 KB. El original sin medir.

## Fase 3: reproductor multimedia (primera versión, 2026-12-30)
Código: `reproductor/`. Se abre con `reproductor.exe [--max] archivos o carpetas`. Guarda en
`%LOCALAPPDATA%\SuiteRust\Reproductor` (`SUITE_DATOS` lo cambia, para las pruebas).

- **Hecho:** biblioteca de música (canciones, álbumes, artistas) y de vídeos con las etiquetas y
  portadas de Windows, recientes, cola, listas de reproducción (.m3u8), búsqueda, ordenar, abrir
  archivos, carpetas, direcciones y arrastrar, editar la información de una canción, borrar a la
  Papelera, aleatorio, repetir, -10/+30 s, velocidad, volumen, pantalla completa, minirreproductor,
  teclas multimedia de Windows (SMTC), atajos, color de énfasis y carpetas de la biblioteca.
- **Falta:** ecualizador, tema oscuro, instancia única, botones en la miniatura de la barra de tareas,
  carátula en los controles de Windows, portadas de internet, transmitir, CD, subtítulos, elegir
  varios a la vez y reordenar la cola arrastrando.
- **Sin probar:** teclas multimedia, abrir una dirección, cuadros de abrir, borrar, propiedades,
  abrir ubicación, cambiar el nombre de una lista y arrastrar archivos.
- Probado en pantalla con canciones mudas y vídeos de prueba: bibliotecas, reproducir, vista de lo que
  suena, vídeo, minirreproductor, cola, listas, editar etiquetas, búsqueda y configuración. Medido: 0 ms
  de CPU por segundo en reposo, 6 sonando audio, 59 con un vídeo de 720p; 17 MB de memoria privada
  (48 con vídeo), ejecutable de 643 KB. El original sin medir.

## Fase 4: explorador de archivos (primera versión, 2026-12-30)
Código: `explorador/`. Se abre con `explorador.exe [--max] carpeta` (o `/select,archivo`). Guarda en
`%LOCALAPPDATA%\SuiteRust\Explorador` (`SUITE_DATOS` lo cambia, para las pruebas).

- **Toma de Windows:** las carpetas de Acceso rápido (ancladas y frecuentes), si se ven ocultos y
  extensiones, y si el árbol se despliega solo. Anclar y desanclar son las órdenes de Windows.
- **Hecho:** pestañas, barra de direcciones, historial, árbol, Inicio (acceso rápido, recientes,
  favoritos), Galería, Este equipo, ocho vistas, ordenar, agrupar, selección, renombrar, nuevo, borrar y
  restaurar, deshacer, copiar y pegar, arrastrar y soltar, comprimir, extraer (zip, 7z, rar, tar, gz),
  búsqueda, panel de detalles y de vista previa, menú propio y menú clásico con los de otros programas,
  propiedades de Windows, Papelera (con sus columnas), aviso de cambios en la carpeta.
- **Comprimidos con doble clic:** se entra solo si el programa predeterminado es el de Windows; si no
  (en este PC, WinRAR), se abre ese, como hace el Explorador.
- **Falta:** filtrar, Galería en filas justificadas, "Compartido" y "Actividad" de Inicio, estado de
  OneDrive, bibliotecas, elegir columnas, reordenar pestañas, renombrar con dos clics lentos, tema
  oscuro. Los cuadros "Abrir" y "Guardar" de otros programas siguen siendo de Windows.
- **Sin probar:** copiar, cortar y pegar (el portapapeles estaba ocupado), arrastrar y soltar (necesita
  el ratón), anclar y desanclar, vaciar la Papelera, "Restaurar todos", fondo de pantalla, compartir,
  "Abrir con", abrir en Terminal, teléfonos, red y abrir un comprimido con doble clic.
- Probado en pantalla (maximizada): navegación, pestañas, vistas, ordenar, agrupar, menús, menú clásico,
  nueva carpeta con renombrado, borrar y deshacer, comprimir, extraer, girar, búsqueda, zip por dentro,
  Papelera, Inicio, Galería y Este equipo. Medido: 0 ms de CPU por segundo en reposo, 10,2 MB de memoria
  privada en una carpeta y 13,4 en Inicio (22 tras la Galería), ejecutable de 860 KB. El original sin medir.

## Fase 5: instalador (primera versión, 2026-12-30)
Código: `instalador/` (Python con pywebview: `instalador.py`, `acciones.py`, `ui.html`) y `lanzador/`.
Armar: `powershell -ExecutionPolicy Bypass -File instalador\construir.ps1`, que deja
`instalador\dist\SuiteRust-Instalador.exe` (14,4 MB). Pruebas: `python instalador\pruebas.py` (modo
aislado con `SUITE_INSTALADOR_PRUEBA`, no toca el sistema). Cifras: `instalador\medir.ps1` abre y cierra las
apps y escribe `comparativa.json`.

- **Hecho:** elegir piezas, comparativa con las cifras medidas y sus condiciones, app aparte o reemplazar,
  quitar una o todas (también desde "Aplicaciones instaladas"), tema claro y oscuro.
- **Volver atrás:** cada cambio se anota con el valor anterior (`%LOCALAPPDATA%\SuiteRust\instalacion.json`;
  lo del Administrador, en `HKLM\SOFTWARE\SuiteRust`). Si otro programa cambió un ajuste después, no se pisa.
- **Dónde queda:** las apps en `%LOCALAPPDATA%\Programs\SuiteRust`; el Administrador y el lanzador en
  Archivos de programa; la tarea, `SuiteRustAdministradorDeTareas`, en la raíz del Programador.
- **Parte con permisos:** una sola pregunta de Windows y solo para el Administrador. No toma rutas de
  variables de entorno ni datos de archivos del usuario y comprueba las huellas de lo que copia.
- **Probado en modo aislado:** instalar, cambiar de modo y quitar dejan el registro como estaba
  (`pruebas.py`).
- **Instalación real (2026-12-31, una PC, Windows 11 26300.10251):** las nueve desde el `.exe`, con la
  pregunta de permisos; carpetas, taskmgr y Ctrl+Mayús+Esc, tecla de calculadora (simulada), abrir
  archivos con Fotos, Reproductor, Bloc y Paint, los accesos del menú Inicio, y quitar todo desde la copia
  de desinstalación: el registro y las carpetas quedaron igual que antes, y Defender no marcó nada.
- **Win+E no funcionó** en esa PC: ni con `OpenNewWindow` ni con `open` redirigidas en HKCU, y tampoco
  después de reiniciar el Explorador. La acción sí abre la de la suite si se invoca.
- **Sin probar:** elegir como predeterminada en Configuración, el permiso dado por otra cuenta de
  administrador y otras versiones de Windows.
- **Límites:** el `.exe` va sin firma (Windows avisa "editor desconocido") y, como todo `.exe` de
  PyInstaller de un solo archivo, se descomprime en la carpeta temporal del usuario, también con permisos:
  un programa malicioso ya metido en la cuenta podría aprovecharlo. Se publicó sin firmar (v0.1.0).

## Fase 6: segunda tanda (desde 2026-12-30)
Para ahorrar memoria y completar Windows 11, de la más chica a la más grande y primero que existan todas:
Bloc de notas, Calculadora, Recortes, Paint y Configuración (con todas sus funciones; lo que Windows solo
deja cambiar en la suya —apps predeterminadas, PIN, cuenta de Microsoft— abre la página original).
Los ajustes del sistema para gastar menos (widgets, sugerencias, apps en segundo plano) no van en la
suite. Ya están en el instalador y en el README.

- **En el instalador:** el Bloc se reemplaza como Fotos (se elige en Configuración); la Calculadora toma la
  tecla de calculadora (`HKCU\...\Explorer\AppKey\18`); Recortes, Paint y Configuración van solo aparte.
  La clave por usuario funciona (probada con la tecla simulada; las guías solo documentan la de todo el
  equipo, HKLM).

- **Bloc de notas** (hecho): pestañas, sesión que se recupera, buscar/reemplazar, ir a línea, zoom,
  codificaciones, configuración, tema claro/oscuro. Falta: comparar con el original, lista de fuentes
  completa, Markdown, corrector, composición IME, lectores de pantalla. Sin probar: imprimir, configurar
  página, AltGr en un teclado real.
- **Calculadora** (hecha): estándar, científica, programador, cálculo de fecha y 12 conversores, con
  historial, memoria, "mantener en primer plano" y números de 40 cifras. Falta: gráficas, moneda (necesita
  internet), comparar con la original, singular en "Aproximadamente igual a", lectores de pantalla.
- **Recortes** (hecho): modos rectangular, ventana, pantalla completa y forma libre, retraso, bolígrafo,
  resaltador, borrador, formas, recortar, deshacer, copiar, guardar y guardado automático. Falta: grabar
  la pantalla en video, texto sobre la captura y OCR, comparar con el original, atajo Impr Pant, lectores
  de pantalla. Sin probar: la captura real a pantalla completa, varios monitores, copiar al portapapeles.
- **Paint** (hecho): lápiz, nueve pinceles, borrador, balde, selector de color, lupa, 23 formas, selección
  rectangular y libre, texto, capas, deshacer, recortar, girar, voltear, cambiar tamaño e inclinar, reglas,
  cuadrícula, zoom y fondo de escritorio. Falta: imprimir, las funciones con IA (quitar fondo, Cocreator,
  borrado generativo), estilos de trazo para las formas, presión del lápiz, comparar con el original,
  lectores de pantalla. Sin probar: los cuadros de abrir y "guardar como", copiar y pegar con el
  portapapeles, fondo de escritorio.
- **Configuración** (hecha): Inicio y las once secciones de Windows 11, con buscador, tema claro/oscuro y
  barra compacta. Lee y cambia pantalla, sonido, energía, dispositivos, red, personalización, aplicaciones,
  cuentas, hora e idioma, juegos, accesibilidad, privacidad y Windows Update; lo que Windows no deja cambiar
  por fuera abre su página. La copia que pide permiso de administrador solo escribe las claves que usan las
  páginas. Falta: moverse con Tab, lectores de pantalla, comparar con la original. Sin probar: ningún cambio
  real en Windows (todo se probó en modo de prueba), incluidos los que piden permiso de administrador.
- Pruebas sin tocar Windows: `SUITE_DATOS` (datos aparte), `SUITE_DISCRETO` (ventana detrás, sin foco),
  `SUITE_OSCURO` (tema oscuro), `SUITE_CAPTURA` (imagen que Recortes usa como pantalla), `SUITE_PRUEBA`
  (Configuración solo anota los cambios, sin aplicarlos), `SUITE_FOTO` (sin el cartel de prueba, para las
  capturas).

## Reglas
- No incluir iconos ni fuentes de Microsoft en el repositorio: usar los del PC en tiempo de ejecución.
- Sin actualizaciones silenciosas como SYSTEM. Sin tocar Defender.
