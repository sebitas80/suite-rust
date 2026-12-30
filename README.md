# Suite Rust para Windows 11 (nombre provisorio)

Administrador de tareas, Fotos, Reproductor multimedia y Explorador de archivos escritos en Rust, con el
aspecto de las apps de Windows 11 y gastando menos memoria. Trae un instalador para ponerlas aparte o en
lugar de las originales, y volver atrás cuando quieras.

**Estado:** primera versión de todo. Faltan funciones y el instalador todavía no se probó con una
instalación real, así que usalo bajo tu responsabilidad. El detalle está en [PLAN.md](PLAN.md), en las
listas «Falta» y «Sin probar» de cada fase.

## Memoria medida

| Pieza | La de Windows | La de Rust |
|---|---|---|
| Administrador de tareas | 114 MB | 16,9 MB |
| Fotos | 92,6 MB | 72,1 MB |
| Reproductor multimedia | 69,4 MB | 13,9 MB |
| Explorador de archivos | 55,5 MB | 8,7 MB |

Medido el 30/12/2026 en un AMD Ryzen 5 7600 con Windows 11, con `instalador/medir.ps1`. Las originales
tienen muchas más funciones. En el Administrador se compara la de Windows con permisos contra la de Rust
sin ellos.

## Compilar

Hace falta Rust y, para el instalador, Python.

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File instalador\construir.ps1   # deja instalador\dist\SuiteRust-Instalador.exe
```

Proyecto propio, sin relación con Microsoft. No incluye iconos ni fuentes de Microsoft: usa los que ya
están en tu PC.

## Licencia

[MIT](LICENSE).
