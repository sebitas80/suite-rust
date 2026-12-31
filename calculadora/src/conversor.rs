//! Conversor de unidades. Cada unidad es su valor en la unidad base, como fracción exacta.
use crate::numero::{Num, Resultado};

pub struct Unidad {
    pub nombre: &'static str,
    num: &'static str,
    /// "pi" en los radianes.
    den: &'static str,
    /// Lo que se suma antes de multiplicar (temperaturas).
    corrimiento: &'static str,
}

const fn u(nombre: &'static str, num: &'static str, den: &'static str) -> Unidad {
    Unidad { nombre, num, den, corrimiento: "0" }
}

const fn t(nombre: &'static str, num: &'static str, den: &'static str, corrimiento: &'static str) -> Unidad {
    Unidad { nombre, num, den, corrimiento }
}

pub struct Categoria {
    pub nombre: &'static str,
    pub glifo: char,
    pub unidades: &'static [Unidad],
    /// Las dos que aparecen elegidas al entrar.
    pub par: (usize, usize),
}

pub const CATEGORIAS: &[Categoria] = &[
    Categoria {
        nombre: "Volumen",
        glifo: '\u{F158}',
        par: (2, 14),
        unidades: &[
            u("Mililitros", "1", "1"),
            u("Centímetros cúbicos", "1", "1"),
            u("Litros", "1000", "1"),
            u("Metros cúbicos", "1000000", "1"),
            u("Cucharaditas (EE. UU.)", "4.92892159375", "1"),
            u("Cucharadas (EE. UU.)", "14.78676478125", "1"),
            u("Onzas líquidas (EE. UU.)", "29.5735295625", "1"),
            u("Tazas (EE. UU.)", "236.5882365", "1"),
            u("Pintas (EE. UU.)", "473.176473", "1"),
            u("Cuartos (EE. UU.)", "946.352946", "1"),
            u("Pulgadas cúbicas", "16.387064", "1"),
            u("Pies cúbicos", "28316.846592", "1"),
            u("Yardas cúbicas", "764554.857984", "1"),
            u("Onzas líquidas (Reino Unido)", "28.4130625", "1"),
            u("Galones (EE. UU.)", "3785.411784", "1"),
            u("Cucharaditas (Reino Unido)", "17.7581640625", "3"),
            u("Cucharadas (Reino Unido)", "17.7581640625", "1"),
            u("Pintas (Reino Unido)", "568.26125", "1"),
            u("Cuartos (Reino Unido)", "1136.5225", "1"),
            u("Galones (Reino Unido)", "4546.09", "1"),
        ],
    },
    Categoria {
        nombre: "Longitud",
        glifo: '\u{ECC6}',
        par: (6, 3),
        unidades: &[
            u("Nanómetros", "0.000000001", "1"),
            u("Micrones", "0.000001", "1"),
            u("Milímetros", "0.001", "1"),
            u("Centímetros", "0.01", "1"),
            u("Metros", "1", "1"),
            u("Kilómetros", "1000", "1"),
            u("Pulgadas", "0.0254", "1"),
            u("Pies", "0.3048", "1"),
            u("Yardas", "0.9144", "1"),
            u("Millas", "1609.344", "1"),
            u("Millas náuticas", "1852", "1"),
        ],
    },
    Categoria {
        nombre: "Peso y masa",
        glifo: '\u{E7B8}',
        par: (7, 10),
        unidades: &[
            u("Quilates", "0.2", "1"),
            u("Miligramos", "0.001", "1"),
            u("Centigramos", "0.01", "1"),
            u("Decigramos", "0.1", "1"),
            u("Gramos", "1", "1"),
            u("Decagramos", "10", "1"),
            u("Hectogramos", "100", "1"),
            u("Kilogramos", "1000", "1"),
            u("Toneladas métricas", "1000000", "1"),
            u("Onzas", "28.349523125", "1"),
            u("Libras", "453.59237", "1"),
            u("Piedras", "6350.29318", "1"),
            u("Toneladas cortas (EE. UU.)", "907184.74", "1"),
            u("Toneladas largas (Reino Unido)", "1016046.9088", "1"),
        ],
    },
    Categoria {
        nombre: "Temperatura",
        glifo: '\u{E9CA}',
        par: (0, 1),
        unidades: &[t("Celsius", "1", "1", "273.15"), t("Fahrenheit", "5", "9", "459.67"), t("Kelvin", "1", "1", "0")],
    },
    Categoria {
        nombre: "Energía",
        glifo: '\u{ECAD}',
        par: (1, 3),
        unidades: &[
            u("Electronvoltios", "0.0000000000000000001602176634", "1"),
            u("Julios", "1", "1"),
            u("Kilojulios", "1000", "1"),
            u("Calorías térmicas", "4.184", "1"),
            u("Calorías alimentarias", "4184", "1"),
            u("Pies-libra", "1.3558179483314004", "1"),
            u("Unidades térmicas británicas", "1055.05585262", "1"),
            u("Kilovatios-hora", "3600000", "1"),
        ],
    },
    Categoria {
        nombre: "Área",
        glifo: '\u{E739}',
        par: (2, 6),
        unidades: &[
            u("Milímetros cuadrados", "0.000001", "1"),
            u("Centímetros cuadrados", "0.0001", "1"),
            u("Metros cuadrados", "1", "1"),
            u("Hectáreas", "10000", "1"),
            u("Kilómetros cuadrados", "1000000", "1"),
            u("Pulgadas cuadradas", "0.00064516", "1"),
            u("Pies cuadrados", "0.09290304", "1"),
            u("Yardas cuadradas", "0.83612736", "1"),
            u("Acres", "4046.8564224", "1"),
            u("Millas cuadradas", "2589988.110336", "1"),
        ],
    },
    Categoria {
        nombre: "Velocidad",
        glifo: '\u{EC4A}',
        par: (2, 4),
        unidades: &[
            u("Centímetros por segundo", "0.01", "1"),
            u("Metros por segundo", "1", "1"),
            u("Kilómetros por hora", "1000", "3600"),
            u("Pies por segundo", "0.3048", "1"),
            u("Millas por hora", "0.44704", "1"),
            u("Nudos", "1852", "3600"),
            u("Mach", "340.3", "1"),
        ],
    },
    Categoria {
        nombre: "Tiempo",
        glifo: '\u{ED5A}',
        par: (4, 3),
        unidades: &[
            u("Microsegundos", "0.000001", "1"),
            u("Milisegundos", "0.001", "1"),
            u("Segundos", "1", "1"),
            u("Minutos", "60", "1"),
            u("Horas", "3600", "1"),
            u("Días", "86400", "1"),
            u("Semanas", "604800", "1"),
            u("Años", "31557600", "1"),
        ],
    },
    Categoria {
        nombre: "Potencia",
        glifo: '\u{E945}',
        par: (1, 2),
        unidades: &[
            u("Vatios", "1", "1"),
            u("Kilovatios", "1000", "1"),
            u("Caballos de fuerza (EE. UU.)", "745.69987158227022", "1"),
            u("Pies-libra por minuto", "1.3558179483314004", "60"),
            u("BTU por minuto", "1055.05585262", "60"),
        ],
    },
    Categoria {
        nombre: "Datos",
        glifo: '\u{E7F1}',
        par: (13, 9),
        unidades: &[
            u("Bits", "1", "1"),
            u("Nibbles", "4", "1"),
            u("Bytes", "8", "1"),
            u("Kilobits", "1000", "1"),
            u("Kibibits", "1024", "1"),
            u("Kilobytes", "8000", "1"),
            u("Kibibytes", "8192", "1"),
            u("Megabits", "1000000", "1"),
            u("Mebibits", "1048576", "1"),
            u("Megabytes", "8000000", "1"),
            u("Mebibytes", "8388608", "1"),
            u("Gigabits", "1000000000", "1"),
            u("Gibibits", "1073741824", "1"),
            u("Gigabytes", "8000000000", "1"),
            u("Gibibytes", "8589934592", "1"),
            u("Terabits", "1000000000000", "1"),
            u("Tebibits", "1099511627776", "1"),
            u("Terabytes", "8000000000000", "1"),
            u("Tebibytes", "8796093022208", "1"),
            u("Petabytes", "8000000000000000", "1"),
            u("Pebibytes", "9007199254740992", "1"),
        ],
    },
    Categoria {
        nombre: "Presión",
        glifo: '\u{E9D9}',
        par: (1, 5),
        unidades: &[
            u("Atmósferas", "101325", "1"),
            u("Bares", "100000", "1"),
            u("Kilopascales", "1000", "1"),
            u("Milímetros de mercurio", "133.322387415", "1"),
            u("Pascales", "1", "1"),
            u("Libras por pulgada cuadrada", "6894.757293168", "1"),
        ],
    },
    Categoria {
        nombre: "Ángulo",
        glifo: '\u{2220}',
        par: (0, 1),
        unidades: &[u("Grados", "1", "1"), u("Radianes", "180", "pi"), u("Gradianes", "0.9", "1")],
    },
];

fn valor(s: &str) -> Num {
    if s == "pi" { Num::pi() } else { Num::leer(s).unwrap_or_default() }
}

impl Unidad {
    /// Este valor en la unidad base.
    fn a_base(&self, x: &Num) -> Resultado {
        x.sumar(&valor(self.corrimiento))?.por(&valor(self.num))?.entre(&valor(self.den))
    }
    fn de_base(&self, x: &Num) -> Resultado {
        x.por(&valor(self.den))?.entre(&valor(self.num))?.restar(&valor(self.corrimiento))
    }
}

pub fn convertir(c: &Categoria, de: usize, a: usize, x: &Num) -> Resultado {
    if de == a {
        return Ok(x.clone());
    }
    c.unidades[a].de_base(&c.unidades[de].a_base(x)?)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn conv(categoria: &str, de: &str, a: &str, x: &str) -> String {
        let c = CATEGORIAS.iter().find(|c| c.nombre == categoria).unwrap();
        let i = |n: &str| c.unidades.iter().position(|u| u.nombre == n).unwrap();
        convertir(c, i(de), i(a), &Num::leer(x).unwrap()).unwrap().mostrar(12, '.', None, false)
    }

    #[test]
    fn conversiones_conocidas() {
        assert_eq!(conv("Longitud", "Pulgadas", "Centímetros", "1"), "2.54");
        assert_eq!(conv("Longitud", "Millas", "Kilómetros", "10"), "16.09344");
        assert_eq!(conv("Temperatura", "Celsius", "Fahrenheit", "100"), "212");
        assert_eq!(conv("Temperatura", "Fahrenheit", "Celsius", "-40"), "-40");
        assert_eq!(conv("Temperatura", "Celsius", "Kelvin", "0"), "273.15");
        assert_eq!(conv("Datos", "Gigabytes", "Megabytes", "2"), "2000");
        assert_eq!(conv("Datos", "Gibibytes", "Mebibytes", "1"), "1024");
        assert_eq!(conv("Velocidad", "Metros por segundo", "Kilómetros por hora", "10"), "36");
        assert_eq!(conv("Ángulo", "Grados", "Radianes", "180"), "3.14159265359");
        assert_eq!(conv("Peso y masa", "Libras", "Onzas", "1"), "16");
        assert_eq!(conv("Volumen", "Cucharadas (Reino Unido)", "Cucharaditas (Reino Unido)", "1"), "3");
    }

    #[test]
    fn los_pares_por_defecto_existen() {
        for c in CATEGORIAS {
            assert!(c.par.0 < c.unidades.len() && c.par.1 < c.unidades.len(), "{}", c.nombre);
        }
        let v = &CATEGORIAS[0];
        assert_eq!((v.unidades[v.par.0].nombre, v.unidades[v.par.1].nombre), ("Litros", "Galones (EE. UU.)"));
    }
}
