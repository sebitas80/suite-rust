<p align="center">
  <img src="docs/img/portada.jpg" alt="Las nueve apps de la suite: Explorador, Administrador de tareas, Fotos, Reproductor, Configuración, Paint, Recortes, Bloc de notas y Calculadora">
</p>

<h1 align="center">Suite Rust para Windows 11</h1>

<p align="center">
  <b>Nueve apps de Windows escritas de nuevo en Rust:</b> Administrador de tareas, Fotos, Reproductor, Explorador,<br>
  Bloc de notas, Calculadora, Recortes, Paint y Configuración.<br>
  Se ven como los de Windows 11, gastan menos memoria y se pueden instalar aparte o en lugar de los originales.<br>
  <sub>(nombre provisorio)</sub>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-edici%C3%B3n%202024-b7410e?logo=rust&logoColor=white" alt="Rust, edición 2024">
  <img src="https://img.shields.io/badge/Windows%2011-x64-0078d4" alt="Windows 11 x64">
  <img src="https://img.shields.io/badge/estado-primera%20versi%C3%B3n-d29922" alt="Estado: primera versión">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-2ea043" alt="Licencia MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/sebitas80/suite-rust/releases/latest"><img src="https://img.shields.io/badge/Descargar-el%20instalador-0078d4?style=for-the-badge&logo=windows11&logoColor=white" alt="Descargar el instalador"></a>
</p>

<p align="center">
  <a href="#memoria">Memoria</a> ·
  <a href="#las-apps">Las apps</a> ·
  <a href="#instalador">Instalador</a> ·
  <a href="#compilar">Compilar</a> ·
  <a href="#cómo-está-hecho">Cómo está hecho</a> ·
  <a href="#estado-y-plan">Estado y plan</a>
</p>

> [!WARNING]
> Es una primera versión: faltan funciones y el instalador **se probó en una sola PC**.
> Usalo bajo tu responsabilidad.

## Memoria

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/memoria-oscuro.svg">
    <img src="docs/img/memoria-claro.svg" alt="Memoria en MB, la de Windows contra la de Rust: Administrador de tareas 114,3 contra 16,9; Fotos 92,6 contra 72,1; Reproductor 69,4 contra 13,9; Explorador 55,5 contra 8,7; Bloc de notas, sin medir la de Windows, 3,8; Calculadora 24,8 contra 7; Recortes 31,6 contra 3,6; Paint 62,8 contra 13,8; Configuración, sin medir la de Windows, 6,1">
  </picture>
</p>

Y cada app es un solo `.exe` de **entre 0,3 y 1,2 MB**.

<details>
<summary><b>Cómo se midió cada una</b></summary>
<br>

| App | La de Windows | La de Rust | Condiciones |
|---|---:|---:|---|
| Administrador de tareas | 114,3 MB | 16,9 MB | La de Windows ya estaba abierta, con permisos de administrador; la de Rust sin elevar, en Procesos |
| Fotos | 92,6 MB | 72,1 MB | Las dos abriendo la misma foto de 3840×2400 |
| Reproductor multimedia | 69,4 MB | 13,9 MB | Las dos recién abiertas, sin reproducir |
| Explorador de archivos | 55,5 MB | 8,7 MB | Una ventana en `C:\Windows\Web`; en Windows es lo que crece `explorer.exe` al abrirla |
| Bloc de notas | sin medir | 3,8 MB | La de Windows no se abrió: al hacerlo vuelve a mostrar las pestañas guardadas |
| Calculadora | 24,8 MB | 7,0 MB | Las dos recién abiertas |
| Recortes | 31,6 MB | 3,6 MB | Las dos recién abiertas |
| Paint | 62,8 MB | 13,8 MB | Las dos recién abiertas |
| Configuración | sin medir | 6,1 MB | La de Windows ya estaba abierta y no se tocó |

Medido el 30/12/2026 en un AMD Ryzen 5 7600 con Windows 11, con [`instalador/medir.ps1`](instalador/medir.ps1).
**Las originales tienen muchas más funciones**, así que la comparación no es entre cosas iguales.

</details>

## Las apps

> Las capturas son de las apps de Rust, con fotos, archivos, textos y canciones inventados.

### <img src="docs/img/icono-tareas.png" width="24" alt=""> Administrador de tareas

<p align="center">
  <img src="docs/img/administrador-rendimiento.png" width="49%" alt="Pestaña Rendimiento con la gráfica de uso de CPU, tema claro">
  <img src="docs/img/administrador-procesos.png" width="49%" alt="Pestaña Procesos en tema oscuro, filtrada a las cuatro apps de la suite">
</p>

- Todas las pestañas: Procesos, Rendimiento, Historial de aplicaciones, Aplicaciones de arranque, Usuarios,
  Detalles, Servicios y Configuración.
- Procesos en grupos y en árbol, con mapa de calor y red por proceso; buscar por nombre, editor o PID.
- Finalizar, modo de eficiencia, volcado de memoria, prioridad y afinidad; iniciar y detener servicios.
- Gráficas de 60 segundos de CPU, memoria, discos, red y GPU. Tema claro y oscuro.
- Pide permisos de administrador al abrirse, como la original.

**Todavía falta:** algunas columnas y opciones del clic derecho. La columna Disco suma toda la entrada y
salida, así que puede no coincidir con la original.

### <img src="docs/img/icono-fotos.png" width="24" alt=""> Fotos

<p align="center">
  <img src="docs/img/fotos.png" width="49%" alt="Visor de fotos con la tira de miniaturas">
  <img src="docs/img/fotos-editar.png" width="49%" alt="Editor de fotos, en la pestaña Recortar">
</p>

- Los formatos de los códecs de Windows, con GIF animado y la orientación de la cámara.
- Tira de miniaturas, zoom, pantalla completa, presentación e información con histograma.
- **Editar:** recortar, enderezar, girar, luz y color, filtros, quitar manchas y pincel, con deshacer y
  comparar.
- También reproduce vídeo.

**Todavía falta:** galería y búsqueda, favoritos, OCR, subtítulos y recortar vídeo. El borrado generativo y
el desenfoque con IA no se van a hacer (usan modelos de Microsoft). "Quitar manchas" es mucho más simple que
el original.

### <img src="docs/img/icono-reproductor.png" width="24" alt=""> Reproductor multimedia

<p align="center">
  <img src="docs/img/reproductor-albumes.png" width="49%" alt="Biblioteca de música por álbumes, con una canción sonando">
  <img src="docs/img/reproductor-canciones.png" width="49%" alt="Biblioteca de música como lista de canciones">
</p>

- Biblioteca de música y de vídeos con las etiquetas y portadas de tus archivos.
- Cola, listas de reproducción (`.m3u8`), búsqueda y edición de etiquetas.
- Minirreproductor, pantalla completa, velocidad de reproducción y color de énfasis.

**Todavía falta:** ecualizador, tema oscuro, subtítulos, CD, transmitir, portadas de internet y reordenar la
cola arrastrando.

### <img src="docs/img/icono-explorador.png" width="24" alt=""> Explorador de archivos

<p align="center">
  <img src="docs/img/explorador.png" width="49%" alt="Explorador con una carpeta de fotos y el panel de detalles">
  <img src="docs/img/explorador-menu.png" width="49%" alt="Menú de clic derecho sobre una foto">
</p>

- Pestañas, barra de direcciones, árbol, Inicio, Galería, Este equipo, ocho vistas, ordenar y agrupar.
- El menú nuevo de clic derecho y el clásico, con las opciones que agregan otros programas.
- Comprimir en zip y extraer zip, 7z, rar, tar y gz; Papelera, deshacer y panel de vista previa.
- Usa tus carpetas de Acceso rápido y tus preferencias de archivos ocultos y extensiones.

**Todavía falta:** filtrar, bibliotecas, elegir columnas, el estado de OneDrive y el tema oscuro. Los cuadros
"Abrir" y "Guardar" de otros programas siguen siendo los de Windows.

**Ojo:** copiar y pegar, arrastrar y soltar y vaciar la Papelera están hechos pero todavía sin probar.

### <img src="docs/img/icono-bloc.png" width="24" alt=""> Bloc de notas · <img src="docs/img/icono-calculadora.png" width="24" alt=""> Calculadora

<p align="center">
  <img src="docs/img/bloc.png" width="49%" alt="Bloc de notas con una lista escrita en una pestaña">
  <img src="docs/img/calculadora.png" width="49%" alt="Calculadora estándar con el historial de cuentas">
</p>

- **Bloc:** pestañas que vuelven al abrirlo, buscar y reemplazar, ir a una línea, zoom, UTF-8, UTF-16 y ANSI,
  tema claro y oscuro.
- **Calculadora:** estándar, científica, programador, cálculo de fecha y 12 conversores, con historial,
  memoria, "mantener en primer plano" y números de 40 cifras.

**Todavía falta:** en el Bloc, Markdown, corrector y elegir cualquier fuente; en la Calculadora, gráficas y
moneda (necesita internet). Imprimir desde el Bloc está hecho pero sin probar.

### <img src="docs/img/icono-recortes.png" width="24" alt=""> Recortes · <img src="docs/img/icono-paint.png" width="24" alt=""> Paint

<p align="center">
  <img src="docs/img/recortes.png" width="49%" alt="Recortes con una captura marcada con resaltador y bolígrafo">
  <img src="docs/img/paint.png" width="49%" alt="Paint con un paisaje">
</p>

- **Recortes:** rectangular, ventana, pantalla completa o forma libre, con retraso; bolígrafo, resaltador,
  borrador, formas y recortar; copiar, guardar y guardado automático.
- **Paint:** lápiz, nueve pinceles, balde, borrador, selector de color, lupa, 23 formas, selección, texto,
  capas, deshacer, girar, voltear, cambiar tamaño y poner de fondo de escritorio.

**Todavía falta:** en Recortes, grabar video, OCR y texto sobre la captura; en Paint, imprimir y las funciones
con IA. Sin probar: elegir la zona con la pantalla de verdad y copiar y pegar con el portapapeles.

### <img src="docs/img/icono-configuracion.png" width="24" alt=""> Configuración

<p align="center">
  <img src="docs/img/configuracion.png" width="49%" alt="Configuración en la página Colores, tema claro">
  <img src="docs/img/configuracion-oscuro.png" width="49%" alt="Configuración en la página de Accesibilidad, tema oscuro">
</p>

- Inicio y las once secciones de Windows 11, con buscador, tema claro y oscuro y barra compacta.
- Lee y cambia pantalla, sonido, energía, dispositivos, red, personalización, aplicaciones, cuentas, hora e
  idioma, juegos, accesibilidad, privacidad y Windows Update.
- Lo que Windows no deja cambiar por fuera (PIN, cuenta de Microsoft, apps predeterminadas) abre su página.
- La parte que pide permisos de administrador solo puede escribir las claves que usan sus páginas.

**Todavía falta:** moverse con Tab y lectores de pantalla.

**Ojo:** se probó solo en un modo que anota los cambios sin aplicarlos. Ningún cambio real en Windows está
verificado todavía.

## Instalador

<p align="center">
  <img src="docs/img/instalador.png" width="72%" alt="Ventana del instalador, con una tarjeta por app que compara memoria, procesador y disco">
</p>

Escrito en Python y empaquetado en un `.exe`. Elegís qué apps querés y, para cada una, si va **aparte** o
**reemplaza** a la original:

| App | Qué hace al reemplazar | Permisos |
|---|---|---|
| Administrador de tareas | Ctrl+Mayús+Esc y taskmgr abren este, sin que Windows pregunte cada vez | De administrador, una vez |
| Explorador de archivos | Las carpetas abren este; según la versión de Windows, Win+E puede seguir abriendo el de Windows. El escritorio y la barra no cambian | Ninguno |
| Fotos, Reproductor y Bloc | Los registra; vos los elegís como predeterminados en Configuración (Windows lo exige) | Ninguno |
| Calculadora | La tecla de calculadora del teclado abre esta | Ninguno |

Recortes, Paint y Configuración van solo **aparte**: no hay forma de que ocupen el lugar de las de Windows sin
tocar el sistema.

- **Se puede volver atrás.** Cada cambio se anota con el valor que había, y si otro programa lo tocó después
  no se pisa. Se quita desde el instalador o desde "Aplicaciones instaladas".
- **No borra ni modifica las apps de Windows.**
- **Probado con una instalación real en una sola PC** (Windows 11, compilación 26300): instalar las nueve,
  usar cada reemplazo y desinstalar dejó el registro y las carpetas como estaban. Ahí Win+E siguió abriendo el
  Explorador de Windows; la tecla de calculadora se probó simulada.
- **Sin probar:** elegirlas como predeterminadas en Configuración y el permiso dado por la cuenta de otro
  administrador.
- El `.exe` no está firmado: Windows avisa "editor desconocido" y, si lo bajaste, puede que tengas que tocar
  **Más información → Ejecutar de todas formas**.

## Compilar

El instalador ya armado está en [Releases](https://github.com/sebitas80/suite-rust/releases/latest). Para
compilarlo hace falta Windows 11 x64, [Rust](https://rustup.rs) con las herramientas de C++ de Visual Studio
y, solo para el instalador, Python 3.

```powershell
git clone https://github.com/sebitas80/suite-rust
cd suite-rust
cargo build --release        # las apps quedan en target\release
```

```powershell
# El instalador: queda en instalador\dist\SuiteRust-Instalador.exe
powershell -ExecutionPolicy Bypass -File instalador\construir.ps1

# Pruebas del instalador (no tocan el sistema) y de las apps
python instalador\pruebas.py
$env:__COMPAT_LAYER = 'RunAsInvoker'; cargo test --release
```

## Cómo está hecho

Las apps dibujan su interfaz con Direct2D y DirectWrite: sin Electron, sin WebView y sin WinUI. Los iconos y
las fuentes son los que ya están en tu PC.

```text
kit/            lo común: ventana con Mica, dibujo, menús, cuadros de texto
tareas/         Administrador de tareas
fotos/          visor y editor de fotos y vídeos
reproductor/    Reproductor multimedia
explorador/     Explorador de archivos
bloc/           Bloc de notas
calculadora/    Calculadora
recortes/       Recortes
paint/          Paint
configuracion/  Configuración
lanzador/       abre el Administrador con permisos sin que Windows pregunte
instalador/     el instalador (Python con pywebview) y sus pruebas
herramientas/   manejar y capturar las apps sin tocar el ratón
docs/           capturas de este README e inventario de funciones de las originales
```

<details>
<summary><b>Por qué dibujo propio: los prototipos</b></summary>
<br>

Antes de empezar se armó la misma pantalla (la lista de procesos) de varias formas:

| Interfaz | Memoria |
|---|---:|
| Direct2D propio, por software | 5,5 MB |
| Slint, por software | 6,9 MB |
| Direct2D propio, con GPU | 14 MB |
| WinUI 3 (windows-reactor) | 34,7 MB |
| Slint, con GPU | 46,5 MB |

Memoria privada, mediana de 3 medidas. Se eligió Direct2D propio: control de cada píxel y menos memoria.

</details>

## Estado y plan

Las nueve apps y el instalador existen en su primera versión. Lo que sigue es el detalle: la meta es que
cada pantalla coincida, superpuesta, con una captura de la original y que no falte ninguna función.

Lo que falta y lo que está sin probar, app por app, está en [PLAN.md](PLAN.md).

## Licencia

[MIT](LICENSE). Proyecto independiente, sin relación con Microsoft; Windows es una marca de Microsoft. El
repositorio no incluye iconos ni fuentes de Microsoft.
