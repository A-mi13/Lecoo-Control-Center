<div align="center">
<img src="branding/logo-2.png" alt="Lecoo Control Center logo">

<h1>Lecoo Control Center</h1>

<p>
Десктоп-приложение для управления ноутбуками Lecoo / Emdoor: живая телеметрия, кривые вентиляторов, профили питания, лимиты заряда, подсветка клавиатуры и заднее LED-кольцо — всё работает через Windows-сервис, который общается со встроенным контроллером (EC).
</p>

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D6.svg)](https://github.com/A-mi13/Lecoo-Control-Center)
[![Built with Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB.svg)](https://tauri.app/)
[![Language](https://img.shields.io/badge/language-Rust%20%2B%20React-orange.svg)](https://github.com/A-mi13/Lecoo-Control-Center)
[![Status](https://img.shields.io/badge/status-beta-blue.svg)](https://github.com/A-mi13/Lecoo-Control-Center)

</div>

**Языки:** [English](README.md) · [中文](README_CN.md) · [Русский](README_RU.md)

## Про этот форк

Этот репозиторий — форк проекта [LaVashikk/Lecoo-Control-Center](https://github.com/LaVashikk/Lecoo-Control-Center), который методом обратной разработки расшифровал EC ITE IT5570 / IT8987 в ноутбуках семейства Lecoo Pro 14 (N155) и написал Rust-демон + CLI `lecoo-ctrl` поверх него. **Вся заслуга за исследование EC, IPC-протокол, daemon и CLI принадлежит LaVashikk.**

Что добавляет этот форк:

- **Десктопный GUI на Tauri 2 + React** — полноценная панель управления: live-плитки температур и оборотов, uPlot-график с выбором временного диапазона, переключение режима EC-вентиляторов (Auto / Full), профилей питания и FlexiCharger, подсветка клавиатуры с превью клавиш, конструктор анимаций LED-кольца, Windows-style titlebar с индикатором связи, system tray с быстрыми меню профилей/вентиляторов, автозапуск, темы (light/dark/auto), локализация на трёх языках. *(основная причина существования этого форка.)*
- **MSI-инсталлер, регистрирующий daemon как Windows-сервис** — один файл `LecooControlCenter_*.msi` ставит GUI, daemon и `inpoutx64.dll`, прописывает `LecooControlDaemon` как сервис LocalSystem с автозапуском. После установки GUI открывается как обычная программа — без UAC, без запуска от Администратора руками.
- **Встроенная диагностика для багрепортов** — Settings → Diagnostics → Copy diagnostics собирает версию GUI, инфу о системе, последнюю ошибку daemon'а и хвост лог-файла в markdown-блок, который вставляется прямо в issue. Verbose logging переключается там же.
- **Доработки daemon'а (этот форк)** — восстановление состояния после resume-from-sleep, фикс автозапуска на Windows 11 25H2 (гонка при загрузке между сервисом daemon'а и kernel-драйвером `inpoutx64` теперь переживается ретрай-циклом, а MSI настраивает автоперезапуск сервиса при сбое) и страховка от lock-contention в EC. Server-side вычисление кривой сознательно **не** входит в этот форк — это задача upstream-демона (см. *Known limitations*). Прогресс отражается в [CHANGELOG.md](CHANGELOG.md).

Всё остальное — EC HRAM, PWM, пороги FlexiCharger, LED-анимации, профили плат и определение возможностей, формат IPC — взято из upstream. Форк отслеживает upstream **0.6.0**.

### Поддержка Linux

GUI сейчас только под Windows: он собирается, упаковывается (MSI) и тестируется на Windows. У upstream-демона есть экспериментальная поддержка Linux (EC-бэкенд через `/dev/port` и сервис `systemd`), а код самого GUI в основном платформонезависим — слой IPC уже абстрагирует Windows named pipes и Unix-сокеты, а немногие Windows-only места (AC-статус, «открыть папку логов») имеют Unix-заглушки. Портирование GUI на Linux поэтому реально, но **пока не собиралось и не тестировалось** (трей, кастомный titlebar, автозапуск и упаковка требуют отдельного прохода под Linux). Контрибуции приветствуются.

## Статус

GUI находится в **бета**-стадии. Весь набор функций (shell, телеметрия, дашборд, режимы вентиляторов, power/battery/keyboard, LED ring, settings + tray) реализован и собирается в работающий MSI под Windows. До тэгированной v1.0 остаются daemon-side доработки выше и подписанный release pipeline.

## Скриншоты

<table>
  <tr>
    <td align="center"><img src="branding/screenshots/overview.png" alt="Overview" width="420"><br><sub>Overview · живая телеметрия</sub></td>
    <td align="center"><img src="branding/screenshots/fans.png" alt="Fans" width="420"><br><sub>Fans · Auto / Full режим</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="branding/screenshots/power.png" alt="Power" width="420"><br><sub>Power · профиль + диагностика</sub></td>
    <td align="center"><img src="branding/screenshots/battery.png" alt="Battery" width="420"><br><sub>Battery · FlexiCharger</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="branding/screenshots/keyboard.png" alt="Keyboard" width="420"><br><sub>Keyboard · подсветка</sub></td>
    <td align="center"><img src="branding/screenshots/led-ring.png" alt="LED Ring" width="420"><br><sub>LED Ring · конструктор анимаций</sub></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="branding/screenshots/settings.png" alt="Settings" width="640"><br><sub>Settings · темы, язык, диагностика</sub></td>
  </tr>
</table>

## Возможности

- ✨ **Живая телеметрия** — температуры CPU и системы, обороты вентиляторов CPU/GPU, опрос раз в 3–10 с (на выбор) через IPC. История до 30 минут питает график с диапазонами 30 с / 60 с / 5 м / 30 м и четыре stat-плитки с inline-sparkline.
- 🌡️ **Режимы вентиляторов** — Auto (встроенная термотаблица EC, учитывает активный профиль питания) и Full. **Буст** раскручивает оба вентилятора до предела на 1 или 3 минуты и сам возвращает выбранный режим; таймер живёт в daemon'е, поэтому закрытие приложения не оставит вентиляторы на максимуме. Во сне, при выключении и остановке daemon'а принудительный режим снимается, управление возвращается EC. Ручных оборотов и кривых намеренно нет; см. *Ограничения* ниже.
- ⚡ **Профили питания** — Silent / Default / Performance в один клик из дашборда, страницы Power и system tray, плюс автоматическая смена при подключении и отключении зарядки (по желанию).
- 🔋 **Лимиты заряда (FlexiCharger)** — пресеты, которые daemon сообщает для обнаруженной платы (на семействе N155A: Full / High / Balanced / Maximum Lifespan / Desk Mode), у каждого реальный процентный диапазон и короткое описание. Платы с другим backend'ом заряда получают свой набор опций, а не жёстко заданный список.
- 🩺 **Состояние батареи** — что происходит с батареей прямо сейчас, шкала заряда с отметкой лимита, циклы, напряжение, мощность и оставшееся время. Здоровье и ёмкость видны только там, где контроллер их действительно измеряет (N155A этого не делает). Рядом с пресетами можно задать свой диапазон заряда, если плата это позволяет.
- 🧩 **Контролы по возможностям железа** — GUI спрашивает у daemon'а, что поддерживает плата (`GetCapabilities`), и скрывает то, чем управлять нельзя: вентиляторы, профили питания, подсветка клавиатуры и LED-кольцо отражают реальное железо, а не предполагают Lecoo Pro 14.
- ⌨️ **Подсветка клавиатуры** — пресеты Off / Low / Medium / High + кастомный slider 0–255. Превью из 3 рядов клавиш светится в реальном времени до отправки команды.
- 💡 **Заднее LED-кольцо** — Auto (EC сам), Static (slider 0–255 + кольцо-превью), Animation: полный конструктор дыхания и одиннадцать именованных пресетов. Отдельно задаётся эффект на время сна и мигание при перегреве CPU.
- 🎨 **Темы** — light, dark, auto (по `prefers-color-scheme`). Палитра через CSS-переменные, поэтому графики и LED-превью всегда совпадают с темой.
- 🌍 **Интернационализация** — English, Русский, 中文 из коробки. Язык и тема выбираются в Settings и сохраняются.
- 📌 **System tray** — температуры в подсказке, быстрое переключение профиля и вентиляторов, закрытие в трей и запуск свёрнутым.
- 🔧 **Встроенная диагностика** — кнопка открытия папки логов, «Copy diagnostics» одной кнопкой, runtime-переключатель verbose logging. См. *Сообщить о баге* ниже.

Низкоуровневые команды CLI (`lecoo-ctrl ...`) — см. [upstream README](https://github.com/LaVashikk/Lecoo-Control-Center). CLI в этом форке сохранён без изменений.

## Поддерживаемое оборудование

Это ПО разрабатывается и тестируется в первую очередь на Lecoo Pro 14 (Lecoo N155). Поддержка различных ревизий отслеживается ниже:

| Модель | Ревизия мат. платы | EC-чип | Статус |
| :--- | :--- | :--- | :--- |
| Lecoo Pro 14 Amd (H255) | N155A | IT5571-07 | Подтверждено (работает) |
| Lecoo Pro 14 Intel (Core Ultra 5) | N155D | IT5570-02 | Работает, кроме управления яркостью кнопки питания |
| Lecoo Pro 14 Intel (i5-13420H) | N155C | IT5570? | Вероятно, работает |
| Lecoo Air 16 | N161A | IT5570-02 | Частично: лимиты заряда, информация о батарее, подсветка клавиатуры |

**Примечание:** Теоретически это ПО может работать на других ноутбуках на базе шасси Emdoor, использующих контроллеры ITE IT5570 или IT8987, так как демон включает базовую функцию автоопределения смещения HRAM.

Если вы успешно запустили программу на не указанной в списке ревизии оборудования или на другом шасси Emdoor, пожалуйста, откройте Issue или свяжитесь со мной, чтобы обновить список совместимости!

## Установка

Рекомендованный путь — MSI:

1. Возьми последний `LecooControlCenter_*.msi` со [страницы Releases](https://github.com/A-mi13/Lecoo-Control-Center/releases) (как только выйдет первая тэгированная сборка) **или** собери из исходников (см. ниже).
2. Запусти от Администратора. Инсталлер скопирует GUI и daemon в `C:\Program Files\LecooControlCenter\` и зарегистрирует daemon как Windows-сервис `LecooControlDaemon` (LocalSystem, автозапуск).
3. После установки открывай **Lecoo Control Center** из Пуска — обычным юзером, без UAC. Сервис уже работает в фоне и держит EC.

Проверить сервис:

```powershell
sc query LecooControlDaemon
# ожидается: STATE : 4 RUNNING
```

Чистое удаление: Параметры Windows → Приложения. Инсталлер сам останавливает и удаляет сервис.

## Сборка из исходников

Понадобится:

- [rustup](https://rustup.rs/): нужную версию он возьмёт сам из `rust-toolchain.toml`.
- Node.js 24+ и pnpm 10+ для фронта.
- [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) для Вашей платформы. На Windows это MSVC build tools и WebView2 (предустановлен в Windows 11).

```bash
git clone https://github.com/A-mi13/Lecoo-Control-Center.git
cd Lecoo-Control-Center

# Daemon + CLI (release)
cargo build --release -p lecoo-ec-daemon
cargo build --release -p lecoo-ctrl

# MSI-инсталлер GUI
cd gui
pnpm install
pnpm tauri build
```

`pnpm tauri build` собирает один MSI:

```
target/release/bundle/msi/LecooControlCenter_<version>_x64_en-US.msi
```

В MSI попадают daemon (пересобирается автоматически перед bundle'ом), `inpoutx64.dll` из `libs/` и сам GUI; Windows-сервис прописывается так же как из публичного инсталлера.

Для разработки GUI: `pnpm tauri dev` открывает окно поверх Vite на `localhost:5173`. Rust-бэкенд будет ретраить коннект к daemon'у; если сервис не установлен, в connection-pill будет "Daemon not reachable".

## Анонимная статистика

Daemon достался от исходного проекта и отправляет анонимную статистику **его автору**, а не этому форку: плата, производитель и модель, версия BIOS, CPU, ОС, доступные функции, применённые настройки, температуры, обороты, уровень заряда, предупреждения и ошибки daemon'а. По умолчанию включено. Отключается в **Настройки → Daemon → Анонимная статистика**; выбор сохраняется при обновлении и сбросе настроек.

## Сообщить о баге

Если что-то ведёт себя странно, проще всего отправить issue прямо из GUI:

1. Откройте **Settings → Diagnostics → Copy diagnostics**. В буфер попадёт markdown-блок с версией GUI, инфой об OS, последней ошибкой daemon'а и хвостом текущего лога.
2. Вставьте его в новый issue: <https://github.com/A-mi13/Lecoo-Control-Center/issues>.

Если баг непостоянный — включите **Verbose logging**, воспроизведите проблему, потом снова Copy diagnostics. В бандле будут `debug`-логи. Кнопка "Open log folder" рядом открывает `%LOCALAPPDATA%\Lecoo Control Center\logs\`, где лежат суточные ротированные логи.

Баги, явно относящиеся к daemon / CLI / EC-слою, можно и нужно дублировать в upstream: <https://github.com/LaVashikk/Lecoo-Control-Center/issues> — там их больше людей увидит, а наши фиксы туда тоже летят, когда применимо.

## Ограничения

- **MSI ещё не подписан.** При первом запуске Windows SmartScreen напишет "unrecognized app" — *More info → Run anyway*. Подпишем как только GUI выйдет на тэгированный релиз.
- **Пользовательских кривых нет.** Считать кривую на стороне GUI (как в `0.1.0` / `0.1.1`) значит дёргать EC несколько раз в секунду. На этих платах обращения к EC через port-I/O часто триггерят SMI (System Management Interrupt), которые на короткое время блокируют весь процессор — это видно как DPC latency, заикания звука, фризы в играх. Корректная реализация требует hysteresis, failsafe-on-crash и тюнинга под каждую ревизию платы — это задача upstream-демона, и мы подключим GUI к ней когда она появится. Пока правильный ответ — встроенная термотаблица EC (режим Auto).
- **In-app updater только показывает страницу релиза**, он не качает и не ставит MSI. Полный Tauri-updater требует подписи бинаря, поэтому пока остаётся в "informational" режиме.
- **Датчики опрашиваются щадяще.** По умолчанию раз в 3 с при открытом окне, раз в минуту при скрытом, в Modern Standby не опрашиваются совсем.
- **LED во сне работает только при настоящем сне.** Windows сообщает сервисам о ждущем режиме, гибернации и быстром запуске одним и тем же событием; daemon различает их по журналу Kernel-Power. Эффект применяется только в Modern Standby, при выключении и гибернации кольцо гаснет.

## Архитектура

Cargo workspace. Основные члены:

```
Lecoo-Control-Center/
├── ipc/        # IPC-протокол поверх named pipe (JSON-фреймы)
├── types/      # Общие типы daemon'а, CLI и GUI
├── daemon/     # Фоновый сервис: EC-драйвер, IPC-сервер, lifecycle
├── cli/        # `lecoo-ctrl` — командная строка
├── gui/        # Tauri 2: Rust back-end + React/TS front-end
└── libs/       # Нативные зависимости (inpoutx64.dll)
```

GUI говорит с daemon'ом через тот же named pipe (`lecoo_ctl_daemon`), что и CLI, так что они уживаются рядом. Rust-часть GUI держит поллер, эмитит события `telemetry` и `connection-status` во вью; действия пользователя (set fan mode, change profile, …) идут обратно через Tauri-команды в тот же IPC.

## Лицензия

[MIT License](LICENSE), как и в upstream.

## Авторы

- **LaVashikk** — автор оригинального [Lecoo-Control-Center](https://github.com/LaVashikk/Lecoo-Control-Center). Сделал обратную разработку HRAM-разметки ITE IT5570 / IT8987, спроектировал IPC-протокол, написал Rust-демон и `lecoo-ctrl` CLI. Этот форк без той работы не существовал бы, и любые правки в EC / daemon / CLI здесь идут с прицелом на upstream.
- **[@A-mi13](https://github.com/A-mi13)** — мейнтейнер форка; отвечает за Tauri 2 + React GUI, MSI-инсталлер и daemon-side правки из *Про этот форк*.
- Сообщество ноутбуков Lecoo / Emdoor — за дампы EC offset'ов и репорты по разным ревизиям материнок в upstream.

## Дисклеймер

Это ПО напрямую управляет EC ноутбука. Неправильная настройка — например, прибить вентилятор к 0 % под нагрузкой — может привести к перегреву и необратимому повреждению железа. **Используя это ПО, ты принимаешь этот риск.** Мейнтейнер форка и автор upstream'а не несут ответственности за ущерб устройству.
