# SHINE GUI

SHINE GUI - Rust tilida native desktop interfeyslar qurish uchun kichik, modulli va kengaytiriladigan GUI kutubxonasi.

Kutubxona widget-based declarative API, persistent element tree, `State<T>` reaktiv modeli, layout va software rendering imkoniyatlarini birlashtiradi.

## Asosiy imkoniyatlar

- Kompozitsiyaga asoslangan layout va widgetlar
- Text, button, input, scroll, dialog va overlay komponentlari
- `State<T>`, subscriber/source protokoli va batched notificationlar
- Headless `Harness` orqali oynasiz testlar
- `tiny-skia` bilan software rendering
- `winit` va `softbuffer` asosidagi desktop window host
- Platform-independent core, event va render modullar

## Platform holati

- Windows: build va avtomatik testlar bajarilgan; real window smoke test hal qilinmagan.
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

## Task Manager example

Task Manager katta UI, SQLite ma'lumotlar ombori, modal, tema va forma oqimlarini amaliy ko'rsatadi.

Kutubxona rootidan ishga tushirish:

```sh
cargo run --manifest-path shine/examples/task-manager/Cargo.toml
```

Testlarni bajarish:

```sh
cargo test --manifest-path shine/examples/task-manager/Cargo.toml
```

Task Manager published crate package'iga kiritilmaydi.

## Arxitektura

- `src/core/`: widget, element, geometry, state va identity
- `src/layout/`: constraints va layout amallari
- `src/widgets/`: UI komponentlari
- `src/runtime/`: frame scheduling, focus, input routing va messaging
- `src/render/`: display list va software renderer
- `src/platform/`: native windowing va desktop backend
- `src/state/`: Source/Subscriber va batching protokoli
- `tests/`: unit, integration va regression testlar

## Hujjatlar

- [Boshlash qo'llanmasi](shine/docs/GETTING_STARTED.md)
- [State API](shine/docs/state.md)
- [Dialoglar va overlaylar](shine/docs/dialogs.md)

## Roadmap

SHINE GUI erta bosqichdagi kutubxonadir. Keyingi ustuvor yo'nalishlar:

- Qo'shimcha platformalarda real window va input testlari
- Text editing xulqini kengaytirish
- Accessibility
- Animatsiya va image/SVG qo'llab-quvvatlash
- GPU rendering imkoniyati

Bu ro'yxatdagi ba'zi imkoniyatlar hozir mavjud emas.

## Litsenziya

SHINE GUI `MIT` yoki `Apache-2.0` litsenziyasi asosida tarqatiladi.

- [MIT License](shine/LICENSE-MIT)
- [Apache License 2.0](shine/LICENSE-APACHE)
- [Litsenziya xulosasi](shine/LICENSE)
