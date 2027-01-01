# Boshlash qo'llanmasi

SHINE UI'ni kichik va o'zgarmas widget tavsifi yordamida quradi. Interaksiya holati - hover, fokus, caret - framework Element state'ida saqlanadi; ilova ma'lumotlari `State<T>`da saqlanishi mumkin.

```rust
use shine_gui::prelude::*;

fn main() -> Result<(), shine_gui::Error> {
    let count = State::new(0);
    App::new()
        .title("Hisoblagich")
        .window_size(Size::new(400.0, 300.0))
        .root(Counter { count })
        .run()
}

struct Counter {
    count: State<i32>,
}

impl Widget for Counter {
    fn children(&self) -> Vec<Child> {
        let value = self.count.get();
        let count = self.count.clone();
        vec![Box::new(
            Column::new()
                .child(Text::new(format!("Bosilgan: {value}")))
                .child(Button::new("Qo'shish")
                    .on_click(move || count.set(count.get() + 1))),
        )]
    }
}
```

## Oyna va runtimeni ishga tushirish

`App::root(...)` bilan asosiy widget beriladi. `App::run()` desktop window hostini ishga tushiradi va platformadan kelgan eventlarni runtime orqali yetkazadi.

## Oynasiz test

UI xulqini desktop window yaratmasdan testlash uchun `Harness`dan foydalaning:

```rust
let mut ui = shine_gui::testing::Harness::new(
    Column::new().child(Text::new("Salom")),
);

assert!(ui.find_text("Salom").is_some());
ui.click_text("Salom");
```

## Custom widget

`Widget` implementatsiyasida odatda `children()` orqali child widgetlar tavsifi qaytariladi. O'lchamini o'zi hisoblaydigan widget `layout()`ni, foydalanuvchi interaksiya holatini esa `handle_event()` yoki element state hooklari orqali boshqarishi mumkin.

Eski yoki ko'p render qilinadigan child elementlarni qayta yaratish kerak bo'lsa, `.child_builder(|| widget)`dan foydalaning.

## Keyingi hujjatlar

- `state.md` - state, batching va background work
- `dialogs.md` - modal, non-modal va nested dialoglar
- `../tests/` - haqiqiy API integration misollari
