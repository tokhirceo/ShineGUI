# SHINE GUI

SHINE GUI - Rust tilida native desktop interfeyslar qurish uchun kichik, modulli va kengaytiriladigan GUI kutubxonasi.

Kutubxona widget-based declarative API, persistent element tree, `State<T>` reaktiv modeli, layout va software rendering imkoniyatlarini birlashtiradi.

## Asosiy imkoniyatlar

- Kompozitsiyaga asoslangan layout va widgetlar
- Text, button, input, scroll, dialog va overlay komponentlari
- `State<T>`, Source/Subscriber va batched notificationlar
- `tiny-skia` orqali software rendering
- `winit` va `softbuffer` asosidagi desktop window host
- Oynasiz UI testlari uchun `Harness`
- Default feature'lar mavjud emas; backend dependency featurelari aniq belgilangan

## Platform holati

- Windows: build va avtomatik testlar o‘tgan; real window smoke test hal qilinmagan.
- Linux X11/Wayland: cross-target compile tekshiruvi o‘tgan; real runtime tekshiruvi hal qilinmagan.
- macOS: cross-target compile tekshiruvi o‘tgan; real runtime tekshiruvi hal qilinmagan.
- Mobil platformalar hozircha qo‘llab-quvvatlanmaydi.

## O'rnatish

```toml
[dependencies]
shine-gui = "0.0.1"
```

Minimal MSRV: Rust `1.89`.

## Hello World

```rust,no_run
use shine_gui::prelude::{App, Center, Size, Text};

fn main() -> Result<(), shine_gui::Error> {
    App::new()
        .title("Hello, SHINE")
        .window_size(Size::new(480.0, 320.0))
        .root(Center::new().child(Text::new("Hello, SHINE!")))
        .run()
}
```

## Task Manager

Mustaqil Task Manager katta UI, SQLite ma'lumotlar ombori, modal, tema va formalarni amaliy namoyish qiladi.

Crate rootidan ishga tushirish:

```sh
cargo run --manifest-path examples/task-manager/Cargo.toml
```

Testlarni bajarish:

```sh
cargo test --manifest-path examples/task-manager/Cargo.toml
```

Task Manager published library package'iga kiritilmaydi.

## API va loyiha tuzilmasi

Umumiy application, widget, layout, state va styling turlari uchun `shine_gui::prelude`dan boshlang.

- `src/core/`: widget, element, geometry va identity
- `src/layout/`: constraints va layout
- `src/widgets/`: UI komponentlari
- `src/runtime/`: frame scheduling, focus va input routing
- `src/render/`: display list va software renderer
- `src/platform/`: native window host
- `src/state/`: Source/Subscriber va batching
- `tests/`: unit, integration va regression testlar

## Hujjatlar

- [Boshlash qo'llanmasi](docs/GETTING_STARTED.md)
- [State API](docs/state.md)
- [Dialoglar va overlaylar](docs/dialogs.md)

## Roadmap

SHINE GUI erta bosqichdagi kutubxonadir. Keyingi ustuvor yo'nalishlar:

- Qo'shimcha platformalarda real window va input testlari
- Text editing xulqini kengaytirish
- Accessibility
- Animatsiya
- Image/SVG qo'llab-quvvatlash
- GPU rendering

Bu yo'nalishlardagi ba'zi imkoniyatlar hozir mavjud emas.

## Litsenziya

SHINE GUI `MIT` yoki `Apache-2.0` litsenziyasi asosida tarqatiladi:

- [MIT License](LICENSE-MIT)
- [Apache License 2.0](LICENSE-APACHE)
- [Litsenziya xulosasi](LICENSE)
