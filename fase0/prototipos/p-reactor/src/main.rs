#![windows_subsystem = "windows"]

use std::{rc::Rc, time::Duration};
use windows_reactor::*;

struct Admin {
    datos: datos::Datos,
    filas: Rc<Vec<datos::Fila>>,
    cpu: f32,
    memoria: f32,
    revision: u64,
    espera: Option<ComponentTask>,
}

#[derive(Clone)]
enum Msg {
    Tick,
}

fn esperar(context: &ComponentContext<Admin>) -> ComponentTask {
    context.spawn_background(|_| {
        std::thread::sleep(Duration::from_secs(1));
        Msg::Tick
    })
}

fn fila(nombre: String, pid: String, cpu: String, mem: String) -> View {
    Grid::new()
        .columns([GridLength::Star(1.0), GridLength::Pixel(90.0), GridLength::Pixel(90.0), GridLength::Pixel(110.0)])
        .height(32.0)
        .children((
            TextBlock::new().text(nombre),
            TextBlock::new().text(pid).grid_column(1),
            TextBlock::new().text(cpu).grid_column(2),
            TextBlock::new().text(mem).grid_column(3),
        ))
        .into()
}

impl Component for Admin {
    type Input = ();
    type Message = Msg;

    fn create(_: &(), context: &ComponentContext<Self>) -> Self {
        let mut datos = datos::Datos::nuevo();
        let foto = datos.leer();
        Self {
            datos,
            filas: Rc::new(foto.filas),
            cpu: foto.cpu,
            memoria: foto.memoria,
            revision: 0,
            espera: Some(esperar(context)),
        }
    }

    fn update(&mut self, _: Msg, context: &ComponentContext<Self>) {
        let foto = self.datos.leer();
        self.filas = Rc::new(foto.filas);
        self.cpu = foto.cpu;
        self.memoria = foto.memoria;
        self.revision += 1;
        self.espera = Some(esperar(context));
    }

    fn view(&self, _: &(), context: &mut ViewContext<Self>) -> View {
        context.window_visuals(WindowVisuals::new().client_size(1000.0, 640.0).backdrop(SystemBackdrop::Mica));
        let claves = Rc::clone(&self.filas);
        let filas = Rc::clone(&self.filas);
        let fuente = VirtualSource::new(
            self.revision,
            self.filas.len(),
            move |i| claves[i].pid as u64,
            move |i| {
                let f = &filas[i];
                fila(f.nombre.clone(), f.pid.to_string(), format!("{:.1} %", f.cpu), format!("{:.1} MB", f.mb))
            },
        );
        let pagina = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .margin(16.0)
            .children((
                fila(
                    "Nombre".into(),
                    "PID".into(),
                    format!("CPU {:.0}%", self.cpu),
                    format!("Memoria {:.0}%", self.memoria),
                ),
                ScrollViewer::new().grid_row(1).content(ItemsRepeater::new().virtual_source(fuente)),
            ));
        context.window_frame(
            "Administrador de tareas (prototipo WinUI)",
            NavigationView::new()
                .is_settings_visible(true)
                .is_pane_open(false)
                .menu_items((
                    NavigationViewItem::new().tag("procesos").content("Procesos").is_selected(true),
                    NavigationViewItem::new().tag("rendimiento").content("Rendimiento"),
                ))
                .content(pagina),
        )
    }
}

fn main() {
    App::run_component::<Admin>(()).unwrap();
}
