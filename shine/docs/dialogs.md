# Dialog va overlay

Dialog sahifa ustiga ko'rsatiladigan oddiy widget tree'dir. Uning contentini istalgan mavjud widgetdan qurish mumkin.

## Modal dialog

```rust
let overlay = ctx.overlay().expect("runtime ichida bo'lish kerak");

let dialog = overlay.show_dialog(|dialog: &DialogHandle<bool>| {
    let yes = dialog.clone();
    DialogFrame::new()
        .title("O'chirish?")
        .content(Text::new("Bu amalni ortga qaytarib bo'lmaydi."))
        .action_builder(move || {
            let yes = yes.clone();
            Button::new("O'chirish")
                .on_click(move || yes.close_with(true))
        })
});

dialog.on_closed(|result| println!("Natija: {result:?}"));
```

Modal dialog quyidagilarni boshqaradi:

- Sahifadagi pointer va keyboard inputni bloklash
- Tab traversali dialog ichida qolishini ta'minlash
- Escape bilan yopish
- Yopilgach avvalgi fokusni tiklash
- Tashqi sahifani modal ochilganida qayta rebuild qilmaslik

Tashqi maydon bosilganda yopilishi uchun:

```rust
OverlaySpec::new(|| Text::new("Dialog")).dismiss_on_barrier_tap(true)
```

## Non-modal overlay

```rust
OverlaySpec::new(|| Text::new("Bildirishnoma"))
    .non_modal()
    .align(OverlayAlignment::BottomRight)
```

Non-modal overlay sahifa interaksiysini yopmaydi.

## Nested overlay

Bitta dialog ichidan ikkinchi overlay ochish mumkin. Outer overlay yopilganda unga tegishli nested entrylar ham yopiladi.

## Hozircha mavjud emas

- Animation
- Native window dialog
- Sheet modal
- Shadow/blur effektlari

Ishchi misollar: `tests/overlay.rs` va `tests/dialogs.rs`.
