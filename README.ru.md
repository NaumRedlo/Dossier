<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/dossier-wordmark.png">
    <img src="docs/dossier-wordmark-light.png" width="252" alt="Dossier">
  </picture>
</h1>

<p align="center">
  <a href="README.md">English</a> | <strong>Русский</strong>
</p>

<p align="center">
  Десктопный компаньон для osu!: просмотр реплеев, рендер видео, сборка маппулов и дуэли 1 на 1.
</p>

<p align="center">
  <a href="https://github.com/NaumRedlo/Dossier/releases"><img src="https://img.shields.io/github/v/release/NaumRedlo/Dossier?include_prereleases&style=flat-square&label=release&labelColor=18181b&color=d94a4a" alt="Последний релиз"></a>
  <a href="https://github.com/NaumRedlo/Dossier/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/NaumRedlo/Dossier/ci.yml?branch=continuum&style=flat-square&label=build&labelColor=18181b" alt="Статус сборки"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-27272a?style=flat-square&labelColor=18181b" alt="Windows | macOS | Linux">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/NaumRedlo/Dossier?style=flat-square&labelColor=18181b&color=27272a" alt="Лицензия MIT"></a>
  <a href="https://github.com/NaumRedlo/Dossier/releases"><img src="https://img.shields.io/github/downloads/NaumRedlo/Dossier/total?style=flat-square&label=downloads&labelColor=18181b&color=27272a" alt="Скачивания"></a>
</p>

<p align="center">
  <a href="https://github.com/NaumRedlo/Dossier/releases"><strong>Скачать последний релиз</strong></a> |
  <a href="#что-умеет-досьер">Что умеет Досьер</a> |
  <a href="#запуск">Запуск</a> |
  <a href="#сборка-из-исходников">Сборка из исходников</a> |
  <a href="docs/README.md">Документация</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/screens/astral-quantization.png">
    <img src="docs/screens/astral-quantization.webp" width="880" alt="Досьер воспроизводит игру Welter на сложности OKSY карты Astral Quantization, обновляя комбо и оценки попаданий.">
  </picture>
  <br>
  <em>Видео отрендерено напрямую из реплея движком Досьера.</em>
</p>

## Что умеет Досьер

Досьер подключается к локальной папке osu!stable или osu!lazer, симулирует игры из файлов `.osr` и `.osu` и объединяет этот движок с инструментами для игроков и маппулеров.

### Реплеи и экспорт видео

Откройте локальный реплей, посмотрите игру со своим скином и хитсаундами, изучите точность и распределение попаданий, экспортируйте ролик в MP4 или отправьте видео другому игроку в Досьере. Движок также умеет сам выбирать главные моменты игры (`exhibit`).

<p align="center">
  <a href="docs/screens/replay-library.jpg">
    <img src="docs/screens/replay-library.jpg" width="820" alt="Библиотека реплеев Досьера: список локальных игр слева и карточка точности, PP, комбо и попаданий справа.">
  </a>
</p>

Подробнее: [Как выбираются хайлайты (English)](docs/exhibit.md)

### Маппулы и коллекции

Собирайте пулы из своей библиотеки карт, по ссылкам с сайта osu!, из игровых коллекций или по подсказкам Камертона. Можно создавать свои слоты с нужным цветом, перетаскивать карты между слотами, публиковать пулы и коллекции в каталог (публично, приватно или по расписанию с коротким кодом), сохранять картинку пула в PNG или файл `.pool`, а также записывать коллекции напрямую в `collection.db` игры (с автоматическим бэкапом перед записью).

| Просмотр пула | Редактор пула |
| --- | --- |
| [![Просмотр пула со спектром модов, звёздами и карточками слотов](docs/screens/pool-detail.jpg)](docs/screens/pool-detail.jpg) | [![Редактор пула со списком слотов, перетаскиванием и инспектором слота](docs/screens/pool-editor.jpg)](docs/screens/pool-editor.jpg) |

Подробнее: [Правила пуллинга и отбора в каталог](docs/pooling-rules.md)

### Дуэли 1 на 1 и просмотр матчей

Вызовите другого игрока напрямую или встаньте в рейтинговую очередь Glicko-2 в osu!standard. Досьер сам подбирает пул из 9 карт под уровень пары, ведёт драфт банов и пиков, управляет комнатами Bancho для osu!stable и поддерживает матчи в osu!lazer, а зрителям показывает оба игровых поля рядом в реальном времени.

| Драфт: баны и пики | Просмотр дуэли в реальном времени |
| --- | --- |
| [![Игроки банят и пикают карты из пула дуэли](docs/screens/duel-draft.jpg)](docs/screens/duel-draft.jpg) | [![Два игровых поля рядом в режиме зрителя дуэли](docs/screens/duel-watch.jpg)](docs/screens/duel-watch.jpg) |

Подробнее: [Правила дуэлей и устройство комнат (English)](docs/duels.md)

### Сообщество и Witness

- **Сообщество и Telegram.** Вход через аккаунт osu! открывает отправку клипов друзьям, профили игроков и публикацию пулов. Привязка Telegram подключает [бота 1984](https://github.com/NaumRedlo/1984) для уведомлений о матчах и команд в чате.
- **Witness.** Отдельный вспомогательный процесс (`witness.exe`) в режиме только чтения считывает память запущенной osu!stable, ничего не записывает, не внедряется в клиент и не эмулирует ввод. Он сохраняет сыгранные карты (включая фейлы) как реплеи и питает экспериментальный оверлей. [Что именно читает Witness (English)](docs/witness.md)

*На скриншотах выше показаны тестовые данные. Нажмите на любое изображение, чтобы открыть его в полном размере.*

## Запуск

Скачайте архив под вашу систему со страницы [Releases](https://github.com/NaumRedlo/Dossier/releases), распакуйте его и запустите приложение.

| Система | Архив | Что запускать |
| --- | --- | --- |
| Windows x64 | `windows-x64.zip` | `dossier.exe` |
| macOS (Apple silicon, 11+) | `macos-arm64.zip` | `Dossier.app` |
| macOS (Intel, 11+) | `macos-x64.zip` | `Dossier.app` |
| Linux x64 | `linux-x64.zip` | `dossier` |

Первая настройка:

1. Укажите в настройках папку с osu!stable или osu!lazer, чтобы Досьер нашёл ваши карты, скины и реплеи.
2. Для экспорта в MP4 Досьер умеет сам скачать проверенную по SHA-256 сборку FFmpeg прямо из приложения или использовать уже установленный `ffmpeg` из `PATH`.
3. Язык интерфейса (русский / английский) и тему оформления (классическая / зимняя) можно переключить в настройках в любой момент.

## Точность движка

Файл `.osr` хранит координаты курсора, нажатия клавиш и итоговые счётчики, но не хранит результат каждого отдельного объекта. Досьер разбирает соответствующую карту `.osu` вместе с реплеем, восстанавливает оценки по каждому объекту (включая тики, реверсы и хвосты слайдеров) и уже по этим событиям рисует кадры и сводит хитсаунды.

На октябрьской проверке корпуса 2026 года движок точно воспроизвёл количество попаданий и максимальное комбо на **181 из 191** уникальных реплеев. Из 187 игр со сравнением счёта **186** уложились в погрешность 0.5% от записанного результата (максимальное расхождение: 0.57%).

Подробности: [Замеры и воспроизведение проверки (English)](docs/corpus-status.md) и [Известные отличия от stable (English)](docs/stable-fidelity.md).

## Сборка из исходников

Нужен установленный стабильный компилятор Rust. На Debian и Ubuntu дополнительно потребуется пакет `libasound2-dev` для звука.

```sh
cargo run --locked --release --manifest-path native/Cargo.toml --bin dossier
```

Инструменты командной строки находятся в корневом workspace. Чтобы прочитать заголовок реплея, достаточно самого файла `.osr`:

```sh
cargo run --locked --release -p dossier-cli -- inspect "path/to/replay.osr"
```

<details>
<summary>Команды CLI для анализа и рендера</summary>

```
dossier assay   [OPTIONS] <map.osu>           звёзды и pp карты с учётом модов и игры
dossier inspect [--json] <replay.osr>...      чтение заголовка реплея без файла карты
dossier judge   [OPTIONS] <replay.osr>...     симуляция игры и сверка с заголовком
dossier corpus  [OPTIONS] <replay.osr>...     прогон папки реплеев против эталонов
dossier sliders [OPTIONS] <replay.osr>...     разбор оценок слайдеров по частям
dossier errors  [OPTIONS] <replay.osr>...     распределение попаданий по тайминговым окнам
dossier score   [OPTIONS] <replay.osr>...     пошаговый разбор формулы счёта
dossier health  [OPTIONS] <replay.osr>...     проверка, где HP-дрейн прервал бы игру
dossier debug   [OPTIONS] --from <ms> --to <ms> <replay.osr>   разбор отрезка объект за объектом
dossier frame   [OPTIONS] --at <ms> <replay.osr>               рендер одного кадра в PNG
dossier video   [OPTIONS] <replay.osr>        рендер всей игры в MP4
dossier exhibit [OPTIONS] <replay.osr>        отбор и рендер хайлайтов игры
dossier sounds  [OPTIONS] [-o kit.wav]        прослушивание набора хитсаундов
dossier skin    [OPTIONS] -o <folder>         выгрузка встроенного скина для osu!
```

</details>

<details>
<summary>Структура крейтов и исходников приложения</summary>

| Путь | Назначение |
| --- | --- |
| [crates/dossier-replay](crates/dossier-replay) | Парсер `.osr`: сжатая дорожка курсора, нажатия и метаданные |
| [crates/dossier-beatmap](crates/dossier-beatmap) | Парсер `.osu` и `.osz`: объекты, тайминг, кривые слайдеров и сториборды |
| [crates/dossier-sim](crates/dossier-sim) | Симуляция реплея по карте с оценкой каждого объекта |
| [crates/dossier-assay](crates/dossier-assay) | Расчёт SR и pp по формулам сложности и производительности osu! |
| [crates/dossier-render](crates/dossier-render) | Отрисовка кадров: скины, курсор, слайдеры, оценки и HUD |
| [crates/dossier-audio](crates/dossier-audio) | Микшер музыки карты и хитсаундов |
| [crates/dossier-produce](crates/dossier-produce) | Конвейер видео: поиск карты и скина, рендер кадров и кодирование |
| [crates/dossier-exhibit](crates/dossier-exhibit) | Алгоритм выбора заметных моментов игры |
| [crates/dossier-cli](crates/dossier-cli) | Консольная утилита `dossier` |
| [crates/dossier-witness](crates/dossier-witness) | Чтение памяти живой сессии osu!stable в режиме только чтения |
| [crates/dossier-witness-overlay](crates/dossier-witness-overlay) | Процесс Windows-оверлея поверх данных Witness |
| [crates/dossier-overlay](crates/dossier-overlay) | Сообщения протокола и правила живых значений между Witness и оверлеями |
| [crates/dossier-hud](crates/dossier-hud) | Вёрстка и отрисовка виджетов оверлея |
| [native/](native/) | Десктопное приложение на iced поверх крейтов движка |
| [tools/](tools/) | Прогон корпуса, сверка с danser, превью дизайна и служебные скрипты |

</details>

## Лицензия и сторонние ресурсы

Код Досьера распространяется под лицензией **MIT**. Подробности в [LICENSE](LICENSE).

Сторонние ресурсы в репозитории сохраняют собственные условия использования:

- **Шрифты:** Varela Round, Commissioner, IBM Plex Mono, M PLUS Rounded 1c и JetBrains Mono распространяются по лицензии SIL Open Font License 1.1 (тексты лицензий лежат рядом в `assets/fonts/`).
- **Иконки и знаки:** логотипы платформ из Simple Icons (CC0 1.0), флаги из flag-icons (MIT) и иконки интерфейса из Lucide (ISC), атрибуция указана в `native/assets/`.
