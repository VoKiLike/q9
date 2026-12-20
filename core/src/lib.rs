// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Ядро русскоязычного аналога makes-sense/keyboard.
//!
//! * [`symbols`] — алфавит (33 русские + 26 латинских букв, знаки, управляющие символы) и нормализация;
//! * [`model`] — движок символьной INT8-модели (порт model.c);
//! * [`words`] — словарь MSW1, префиксный поиск, кандидаты в одну правку;
//! * [`engine`] — решения complete / fix / guard;
//! * [`guard`] — сканер секретов и угроз.

mod decision;
pub mod engine;
pub mod guard;
pub mod model;
pub mod ranker;
pub mod symbols;
pub mod words;

pub use engine::{Completion, Engine, Fix};
pub use model::Model;
pub use words::Dictionary;
