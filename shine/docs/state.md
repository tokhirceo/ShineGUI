# State

`State<T>` - arzon va clonelanuvchi reactive qiymat xandasi. Widget build davomida o'qilgan `State<T>` widget elementiga subscriber sifatida bog'lanadi. `set()` subscriber elementni dirty holatga o'tkazadi va keyingi frame o'tishi bilan rebuild qiladi; setning o'zi darhol rebuild qilmaydi.

## Asosiy amallar

- `state.get()` (`T: Clone`) - tracked va nusxa o'qish
- `state.with(|value| ...)` - tracked, katta qiymatlarda nusxalamaydi
- `state.set(value)` - yangi qiymat qo'yadi
- `state.set_if_changed(value)` (`T: PartialEq`) - teng qiymatlarda notification yubormaydi
- `state.update(|value| ...)` - mavjud qiymatni o'zgartiradi
- `batch(|| ...)` - bir nechta o'zgarishni subscriber uchun bitta notificationga guruhlaydi
- `ctx.untracked(...)` yoki `shine_gui::state::untracked(...)` - subscription yaratmasdan o'qish

```rust
let count = State::new(0);
shine_gui::state::batch(|| {
    count.set(1);
    count.set(2);
});
```

## Muhim qoidalar

- `with()` borrow faol turganida shu `State<T>`ga `set()` qilmang.
- Build jarayonida state o'zgartirmang; builddan tashqari UI oqimida qilish tavsiya qilinadi.
- Bitta subscriber bir frame ichida bir necha notification olsa ham odatda bitta rebuild qiladi.

## Boshqa state paradigmalari

Core faqat `Source`, `Subscriber`, notification, tracking va batchingni ta'minlaydi. Signals/Memo, Redux, BLoC yoki Provider kabi APIlarni tashqi adapterlar sifatida qurish mumkin.

Ishchi misollar `tests/extensibility.rs` va `tests/state_core.rs` fayllarida mavjud.

## Tanlash bo'yicha qisqa qoida

- Oddiy widget ma'lumotlari uchun `State<T>`
- Bir nechta qiymatni atomik yangilash uchun `batch`
- Borliqni subscribe qilinadigan taqdim etish uchun `Source` va `Subscriber`
- Boshqa paradigmalar uchun public API ustida tashqi adapter

## Background work

`shine_gui::runtime::channel(|message: Message| ...)` UI thread callback'i va tashqi `Send` xabar yuboruvchisini yaratadi.

```rust
let sender = shine_gui::runtime::channel(|message: u32| {
    println!("UI thread'da qabul qilindi: {message}");
})?;

std::thread::spawn(move || {
    sender.send(42).ok();
});
```

Bunda callback UI thread'da bajariladi. Huddi shunday kanalni `App::channel` va `UiRuntime::channel` ham ta'minlaydi. Buni bajarish uchun avval root runtime o'rnatilgan bo'lishi kerak.
