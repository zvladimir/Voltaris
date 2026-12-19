# Voltaris

[English](README.md) · **Русский** · [Esperanto](README.eo.md)

[![CI](https://github.com/zvladimir/Voltaris/actions/workflows/ci.yml/badge.svg)](https://github.com/zvladimir/Voltaris/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/zvladimir/Voltaris?include_prereleases)](https://github.com/zvladimir/Voltaris/releases)

Настольное приложение для **системного проектирования и анализа дерева питания** (автомобили, спутники, серверы, embedded/платы).
Соберите схему из источников, преобразователей, защиты и нагрузок, затем рассчитайте рабочую точку, выполните переходный процесс, перебор параметров и посмотрите слабые места.

> Voltaris моделирует распределение питания на уровне блоков. Это не замена детальному SPICE-моделированию на уровне компонентов.

![Voltaris — редактор схемы и результаты расчёта](docs/screenshots/screenshot-1.png)

<details>
<summary>Ещё скриншоты</summary>

![Скриншот Voltaris 2](docs/screenshots/screenshot-2.png)

![Скриншот Voltaris 3](docs/screenshots/screenshot-3.png)

</details>

## Зачем Voltaris

- **Видно всё дерево питания**, а не только один преобразователь.
- **Один проект — несколько проверок**: статическая рабочая точка, переходные процессы, сценарии/переборы.
- **Практичный инженерный процесс**: редактируемая блочная модель, найденные проблемы, обычные файлы проекта.

## Возможности

- **Редактор блок схема** питания: источники, преобразователи, нагрузки, защита, соединения, провода.
- **Расчёт рабочей точки**: напряжения узлов, токи ветвей, потери и КПД по всей схеме.
- **Переходные процессы** со встроенным решателем ([`voltaris-solver`](https://github.com/zvladimir/voltaris-solver)) или опционально через ngspice.
- **Сценарии, переборы параметров и временные профили нагрузок** для сравнения режимов.
- **Анализ слабых мест** по результатам расчётов/симуляции.
- **MCP-сервер**: ИИ-агент может читать/считать/править текущий открытый проект через инструменты; изменения видны в окне и поддерживают undo.
- **Файлы проектов**: `.voltaris` (RON), готовые примеры в [`examples/`](examples/README.ru.md).
- **Локализованный интерфейс/справка**: английский, русский, эсперанто.

## Скачать (рекомендуется)

Скачайте Voltaris со страницы **[GitHub Releases](https://github.com/zvladimir/Voltaris/releases/latest)**. Все сборки запускаются без установки Voltaris.

- **Windows x64** — запустите файл `.exe`. Нужен Microsoft Edge WebView2 Runtime.
- **Linux x86_64** — выберите `.AppImage` (нужен FUSE 2) или обычный бинарный файл (нужны WebKitGTK 4.1 и GTK 3). Выполните `chmod +x ФАЙЛ`, подставив имя скачанного файла, затем запустите его командой `./ФАЙЛ`.
- **macOS (Apple Silicon и Intel)** — распакуйте универсальный архив `.zip` и откройте `Voltaris.app`.

В файле `SHA256SUMS` собраны контрольные суммы всех четырёх файлов. При первом запуске Windows и macOS могут запросить подтверждение. Приложение для macOS не прошло нотарификацию Apple.

## Быстрый старт

1. Скачайте релиз (или соберите из исходников ниже).
2. Запустите Voltaris.
3. Откройте пример: [`examples/rover.voltaris`](examples/rover.voltaris).
4. Запустите расчёт (рабочая точка), затем попробуйте transient/сценарии/перебор.

Больше примеров: [`examples/README.ru.md`](examples/README.ru.md).

## Интеграция MCP

В Voltaris есть локальный MCP-сервер для инструментов агента (например, Claude Code), работающий с **тем же открытым состоянием проекта**, что и окно приложения.

- Работает локально на `127.0.0.1` (только localhost).
- Защищён bearer token.
- Режимы доступа: `ReadOnly`, `ReadCalculate`, `Edit`.
- Открытие/сохранение файлов можно ограничить настроенной папкой проекта.
- Включается и настраивается в настройках приложения (раздел MCP).

Чтобы подключить агента (Claude Code): откройте **Settings -> MCP**, включите сервер и скопируйте сгенерированную команду, которая показывается там (в ней уже есть локальный URL и token).

## Статус и ограничения (v0.1)

Voltaris — ранний desktop-релиз (Tauri 2 + ядро на Rust + UI на React), версия **0.1.0**.

- Формат файлов и внутренние интерфейсы могут измениться до `1.0`.
- Сборки могут быть неподписанными (предупреждения ОС ожидаемы).
- ngspice опционален; по умолчанию используется встроенный решатель.
- Модель блочная/системная (не детальное SPICE-моделирование компонентов).
- Крупные модели поддерживаются, но скорость зависит от размера проекта и выбранного анализа.

## Сборка из исходников

### Требования

- **Rust** 1.90+ ([rustup](https://rustup.rs))
- **Системные библиотеки Tauri 2** для вашей платформы: [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
- **Один JS-инструмент** для сборки UI: Deno 2 (рекомендуется), или Node.js + npm, или Bun
- **ngspice** (опционально, для сравнения движков/тестов с ngspice)

Пакеты для Debian/Ubuntu:

```sh
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev \
    libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev
```

### Запуск (dev)

```sh
git clone https://github.com/zvladimir/Voltaris.git
cd Voltaris
cargo run
```

При первой сборке `src-tauri/build.rs` собирает `ui/` первым доступным инструментом (`deno`, `npm` или `bun`) и встраивает результат.
Если JS-инструментов нет, приложение всё равно соберётся из закоммиченного `ui/dist`.

### Сборка релиза

```sh
cargo build --release          # бинарник: target/release/voltaris
npm run tauri build            # установщики через Tauri CLI (package.json)
```

## Тесты и проверки

Те же команды, что и в CI:

```sh
# Rust
VOLTARIS_SKIP_FRONTEND=1 cargo fmt --all --check
VOLTARIS_SKIP_FRONTEND=1 cargo clippy --workspace --all-targets -- -D warnings
VOLTARIS_SKIP_FRONTEND=1 cargo test --workspace

# UI (Deno 2)
deno install --frozen
deno task typecheck
deno task test
deno task build
```

`VOLTARIS_SKIP_FRONTEND=1` отключает пересборку UI во время Rust-сборки.
В Windows PowerShell: `$env:VOLTARIS_SKIP_FRONTEND = "1"`.

## Структура проекта

```text
crates/      Rust workspace крейты (модель, интеграция решателя, engine, анализ, MCP, ...)
src-tauri/   Desktop-приложение (Tauri команды/окно/build script)
ui/          React + TypeScript фронтенд
examples/    Примеры проектов .voltaris
```

## Крейты (для разработчиков)

| Крейт | Назначение |
| --- | --- |
| `voltaris-model` | Модель проекта: блоки, порты, провода, формулы |
| `voltaris-solver` | Отдельный решатель схем (другой репозиторий): [zvladimir/voltaris-solver](https://github.com/zvladimir/voltaris-solver) |
| `voltaris-circuit` | Преобразование проекта в схему |
| `voltaris-ngspice` | Опциональный backend ngspice (netlist/процесс/парсинг вывода) |
| `voltaris-engine` | Слой расчётов: результаты, проверки, выбор движка, sweeps/runs |
| `voltaris-analysis` | Анализ слабых мест |
| `voltaris-jobs`, `voltaris-worker` | Менеджер задач и worker-процессы |
| `voltaris-project` | Формат файла проекта (RON) и миграции |
| `voltaris-library` | Библиотека компонентов |
| `voltaris-core` | Фасад приложения для UI/MCP/Tauri |
| `voltaris-mcp` | MCP-сервер для инструментов агента поверх открытого проекта |
| `voltaris-bench` | Бенчмарки и примеры |

`voltaris-solver` подключён как запинённая git-зависимость (см. `[workspace.dependencies]` в `Cargo.toml`), поэтому соседняя папка с исходниками не нужна.

## Участие в разработке

Issues и pull requests приветствуются.

- Баги/идеи: [GitHub Issues](https://github.com/zvladimir/Voltaris/issues)
- Гайд по контрибьюции: [CONTRIBUTING.ru.md](CONTRIBUTING.ru.md)
- История изменений: [CHANGELOG.md](CHANGELOG.md)

## Безопасность

Если вы нашли проблему безопасности (в том числе связанную с MCP/локальным сервером), см. [SECURITY.md](SECURITY.md).

## Лицензия

Лицензия **MIT**. См. [LICENSE](LICENSE).
