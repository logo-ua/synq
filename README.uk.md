<p><img src="docs/icon.png" width="96" height="96" alt=""></p>

# SYNQ

[English](README.md) | **Українська**

AirPods підключаються до Windows, щойно відкрито кейс. Відкрийте кейс біля комп’ютера, і звук уже у вухах. Без налаштувань Bluetooth і мандрів по меню.

### [Завантажити SYNQ-Setup.exe](https://logo-ua.github.io/synq/download/SYNQ-Setup.exe)

Версія 2.1.1, 0,5 МБ. Windows 10 і 11, 64-розрядна.<br>
Сайт: **[logo-ua.github.io/synq](https://logo-ua.github.io/synq/uk/)**

[![SYNQ: AirPods підключаються до Windows, щойно відкрито кейс](docs/shots/plate-uk.webp)](https://logo-ua.github.io/synq/uk/)

## Встановлення

1. **Відкрийте SYNQ-Setup.exe.** Windows може сказати, що не знає видавця, бо інсталятор не має платного підпису. Натисніть «Докладніше», а тоді підтвердьте запуск.
2. **Натисніть «Встановити».** Оберіть мову й натисніть одну велику кнопку. Права адміністратора не потрібні.
3. **Відкрийте кейс.** Якщо AirPods ще немає у Windows, додайте їх один раз у налаштуваннях Bluetooth. Далі просто відкривайте кейс.

Якщо браузер не хоче зберігати файл `.exe`, візьміть [той самий інсталятор в архіві ZIP](https://logo-ua.github.io/synq/download/SYNQ-Setup.zip).

## Що вміє

- **Сам чує кейс.** AirPods повідомляють усьому довкола, що кришку відкрито. SYNQ слухає цей сигнал і відповідає лише кейсу біля комп’ютера.
- **Перемикає звук.** Звук одразу йде на AirPods, хоч би де він грав досі.
- **Одне клацання або Win + Alt + A.** Підключає й відключає вручну, навіть коли AirPods уже у вухах.
- **Не заважає.** Поверх гри на весь екран чи презентації плашка не з’являється.
- **Пів мегабайта.** Лише значок біля годинника: ні браузера всередині, ні вікна, яке треба закривати.
- **Які AirPods.** AirPods і AirPods Pro, у кейса яких є кришка. AirPods Max підключаються клацанням.

## Що йде в мережу

SYNQ узагалі не виходить в інтернет. Він лише слухає Bluetooth навколо комп’ютера.

Зробив [Gamer Centre](https://logo.ua). Новини: [t.me/Gamer_Centre](https://t.me/Gamer_Centre).

AirPods є торговельною маркою Apple Inc. SYNQ не пов’язаний з Apple.

## Вихідний код

Підключає AirPods до Windows 10 і 11 (64-розрядних), щойно відкрито їхній кейс. У версії 1 програма називалася Khvylia.

Уся на Rust, без браузера й без чужих вікон: значок біля годинника, плашка вгорі екрана і вікно «Про програму», яке малює той самий код на C++, що й вікно інсталяторів. Тому `synq.exe` важить близько 0,6 МБ.

### Як зібрати

Збирається на Linux одразу для Windows. Перевірено на Ubuntu 24.04 з Rust 1.100 і NSIS 3.09. Rust ставить [rustup](https://rustup.rs). На комп’ютері з Windows те саме має працювати в Ubuntu 24.04 усередині WSL, але там ще не пробували.

```sh
sudo apt install g++-mingw-w64-x86-64-posix nsis
rustup target add x86_64-pc-windows-gnu

cargo build --release --target x86_64-pc-windows-gnu
setup/pack.sh                            # SYNQ-Setup.exe і SYNQ-Setup.zip
```

Готова програма лежить у `target/x86_64-pc-windows-gnu/release/synq.exe`.

### Що де лежить

| Файл | Що в ньому |
|---|---|
| `src/brain.rs` | вирішує, що робити. Нічого не знає про Windows, тому кожну ситуацію можна програти в перевірці |
| `src/signal.rs`, `src/radio.rs` | що AirPods повідомляють довкола і як це почути через Bluetooth |
| `src/audio.rs`, `src/devices.rs` | підключення звуку і список навушників у Windows |
| `src/tray.rs`, `src/stage.rs`, `src/paint.rs`, `src/screen.rs` | значок біля годинника, плашка і те, як вони намальовані |
| `src/app.rs` | зв’язує все разом |
| `src/about.rs`, `src/dash` | вікно «Про програму» і спільний художник усіх програм Gamer Centre |
| `res` | іконка, версія, маніфест, шрифт |
| `examples/look.rs` | малює плашку й значки в картинки, на будь-якій системі: `cargo run --example look -- <папка>` |
| `pretend` | вигадані звук і Bluetooth, щоб спробувати програму без справжніх AirPods; лише для перевірок |
| `setup` | інсталятор, спільний для всіх програм: сценарій `setup.nsi`, частина SYNQ у `apps/synq.nsh`, вікно `gc.dll` (код у `gc.cpp`) |
| `native` | художник вікна інсталятора: кольори, форми, шрифт |
| `tools/licenses.py` | збирає ліцензії чужих частин у `licenses.txt` |

### Як змінювати

- Слова п’ятьма мовами: `src/words.rs`.
- Кольори плашки: на початку `src/paint.rs`. Іконка: `res/icon.ico`.
- Номер версії: `Cargo.toml`, `res/synq.rc`, `setup/pack.sh`.
- Слова, кольори, знаки й інсталятор для всіх програм разом робить папка `dash` з окремого архіву `DASH-source.zip`.

### Перевірки

```sh
cargo test
```

### Де програма лежить на комп’ютері

- Програма: `%LOCALAPPDATA%\Programs\SYNQ`
- Журнал: `%LOCALAPPDATA%\SYNQ\log.txt`
- Налаштування: `HKCU\Software\SYNQ`
- Мова: `HKCU\Software\Gamer Centre\SYNQ`, значення `Language` (`en`, `uk`, `ru`, `ro`, `he`); без нього програма говорить англійською

### Чужі частини

Їхні ліцензії зібрано в `licenses.txt`: бібліотеки Rust для Windows, шрифти Exo 2 і Rubik.
