#![windows_subsystem = "windows"]

use slint::{ModelRc, SharedString, StandardListViewItem, Timer, TimerMode, VecModel};
use std::{cell::RefCell, rc::Rc, time::Duration};

slint::slint! {
    import { StandardTableView, Button, VerticalBox } from "std-widgets.slint";

    export component Admin inherits Window {
        title: "Administrador de tareas (prototipo Slint)";
        preferred-width: 1000px;
        preferred-height: 640px;
        default-font-family: "Segoe UI Variable Text";
        in property <[[StandardListViewItem]]> filas;
        in property <string> cpu;
        in property <string> memoria;

        HorizontalLayout {
            VerticalLayout {
                alignment: start;
                width: 140px;
                padding: 8px;
                spacing: 4px;
                Button { text: "Procesos"; primary: true; }
                Button { text: "Rendimiento"; }
            }
            VerticalBox {
                StandardTableView {
                    columns: [
                        { title: "Nombre", horizontal-stretch: 1 },
                        { title: "PID", width: 90px },
                        { title: root.cpu, width: 100px },
                        { title: root.memoria, width: 120px },
                    ];
                    rows: root.filas;
                }
            }
        }
    }
}

fn texto(s: String) -> StandardListViewItem {
    StandardListViewItem::from(SharedString::from(s))
}

fn pintar(ui: &Admin, datos: &mut datos::Datos) {
    let foto = datos.leer();
    let filas: Vec<ModelRc<StandardListViewItem>> = foto
        .filas
        .into_iter()
        .map(|f| {
            ModelRc::new(VecModel::from(vec![
                texto(f.nombre),
                texto(f.pid.to_string()),
                texto(format!("{:.1} %", f.cpu)),
                texto(format!("{:.1} MB", f.mb)),
            ]))
        })
        .collect();
    ui.set_filas(ModelRc::new(VecModel::from(filas)));
    ui.set_cpu(format!("CPU {:.0}%", foto.cpu).into());
    ui.set_memoria(format!("Memoria {:.0}%", foto.memoria).into());
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = Admin::new()?;
    let datos = Rc::new(RefCell::new(datos::Datos::nuevo()));
    pintar(&ui, &mut datos.borrow_mut());
    let (debil, d) = (ui.as_weak(), datos.clone());
    let reloj = Timer::default();
    reloj.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        if let Some(ui) = debil.upgrade() {
            pintar(&ui, &mut d.borrow_mut());
        }
    });
    ui.run()
}
