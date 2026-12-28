// Номера значков приложения в ресурсах exe. Файл включают и `app_icon.rs`, и `build.rs`,
// поэтому здесь нет `//!` и зависимостей.

/// Номер первого ресурса. У основного значка exe номер 32512, а Проводник показывает значок
/// с наименьшим номером, поэтому варианты стоят после него.
pub const FIRST_RESOURCE_ID: u16 = 32601;

/// Направления в порядке номеров ресурсов.
pub const DIRECTIONS: [char; 3] = ['A', 'B', 'V'];

/// Число форм значка.
pub const SHAPES: u8 = 3;

/// Номер ресурса значка: неизвестное направление -> A, форма приводится к 1..=SHAPES.
pub fn resource_id(direction: char, shape: u8) -> u16 {
    let d = DIRECTIONS
        .iter()
        .position(|x| *x == direction)
        .unwrap_or_default() as u16;
    FIRST_RESOURCE_ID + d * u16::from(SHAPES) + u16::from(shape.clamp(1, SHAPES)) - 1
}
