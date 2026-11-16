# SadulOS · учебная ОС на Rust

**x86_64 · BIOS · VGA 80×25 · QEMU**

Ядро загружается с дискового образа и работает без стандартной библиотеки Rust. Рабочий стол предлагает Terminal, Calculator и System Info. В консоли можно проследить путь нажатия клавиши до команды и посмотреть, как объём ОЗУ виртуальной машины влияет на карту памяти.

[Рабочий стол и сценарий показа](docs/tasks/desktop/README.md) · [Протокол испытаний](docs/tasks/desktop/CHECKS.md) · [Архитектура первого этапа](docs/tasks/KERNEL_BASELINE.md) · [Задачи прежней консоли](docs/tasks/README.md)

## Итоговый выпуск OS-52: RAMFS

Terminal, Calculator и System Info запускаются из одного DOS-меню. В Terminal теперь 26 команд, включая семь команд для файлов. **Файлы живут только в памяти гостя.** Esc, `clear` и переход между приложениями их сохраняют; `reboot`, `shutdown` или закрытие QEMU уничтожают. Данные не записываются ни в образ, ни на диск хоста.

### Запуск без сборки

Откройте новый PowerShell на подготовленном ПК. Для показа нужен только QEMU и **локальный** файл `demo/ramfs.bin`; Cargo запускать не надо:

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
Get-FileHash -LiteralPath '.\demo\ramfs.bin' -Algorithm SHA256
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=demo/ramfs.bin" -snapshot -nic none
~~~

Для 256 МиБ измените только `-m 128M` на `-m 256M`. Проверенный файл: **1032704 байт**, SHA256 `39B9C6B03666D35ADBAF96C3351EC9E1322C5D84508E94580F6FCE0ED5C7714F`; профиль `qemu-power`, исходники OS-51: `601ff0704cc704a11c8c383d8210781c04a8ebaa`. В Git находятся исходники и документация, не готовые образы. Исторический выпуск терминала `demo/terminal.bin` и образ рабочего стола ниже не заменены. Питание проверено только в изолированной QEMU PC/TCG (i440fx/PIIX4, ACPI), не на физическом ПК.

### Короткий показ

В новом госте выделен Terminal. Нажмите Enter и введите **внутри SadulOS**, по одной строке:

~~~text
touch hello.txt
write hello.txt Hello SadulOS!
copy hello.txt backup.txt
rename backup.txt demo.txt
del hello.txt
dir
type demo.txt
~~~

Останется один файл `demo.txt` размером 14 байт с текстом `Hello SadulOS!`. Нажмите Esc, войдите в Terminal ещё раз и повторите `type demo.txt`. Чтобы показать потерю данных, выполните гостевую команду `reboot`; после повторной загрузки `dir` покажет `Files: 0  Bytes: 0`.

### Все 26 команд

Команды строчными ASCII; `help имя` показывает синтаксис каждой. Tab дополняет имя команды, стрелки редактируют строку и возвращают последние восемь отправленных команд.

| Назначение | Команды |
|---|---|
| Базовые | `help`, `echo`, `clear`, `about`, `ticks`, `mem`, `history` |
| Система | `ver`, `uptime`, `cpu`, `sysinfo`, `date`, `time` |
| Интерфейс | `calc`, `menu`, `color`, `neofetch` |
| Питание гостя (только qemu-power) | `reboot`, `shutdown` |
| Файлы в RAM | `dir`, `touch`, `write`, `type`, `del`, `rename`, `copy` |

| Синтаксис RAMFS | Что делает |
|---|---|
| `dir` | Показывает имена и длины в порядке записей, число файлов и сумму байтов. |
| `touch NAME` | Создаёт пустой файл. Если имя занято, оставляет файл неизменным. |
| `write NAME [TEXT]` | Заменяет текст существующего файла. Без текста очищает; внешние пробелы убираются, внутренние сохраняются. |
| `type NAME` | Выводит точный текст файла, включая повторные пробелы. |
| `del NAME` | Удаляет один файл; масок нет. |
| `rename OLD NEW` | Переименовывает на месте без замены занятого имени. |
| `copy SRC DST` | Создаёт независимую копию в новом свободном месте; существующее назначение не перезаписывается. |

Один плоский каталог: 16 файлов × 512 байт, не более **8192 байт содержимого** плюс метаданные. Имя 1–24 байта: первая позиция — ASCII-буква или цифра, затем разрешены также точка, дефис и подчёркивание. Поиск не зависит от регистра, исходное написание сохраняется. Текст — печатный ASCII. Одна строка терминала — максимум 72 символа: при одном разделителе `write NAME TEXT` помещает 65 минус длина имени байт текста. 512 — предел внутреннего хранилища, не длина командной строки; многострочной записи нет. История не записывается в файлы. Подкаталогов, дискового драйвера и сети нет.

### Сборка RAMFS с нуля из локальных исходников

На подготовленном Windows-ПК используйте исходники принятого OS-51 либо локальную ветку выпуска `feature/os-52-ramfs-release` с тем же рабочим кодом. Нужны описанные ниже Rust nightly, `rust-src` и `llvm-tools-preview`, bootimage, QEMU, а для офлайн-сборки — уже заполненный кэш зависимостей. В новом PowerShell создайте отдельный путь сборки: прежний `target` и все сохранённые `demo/*.bin` при этом не удаляются и не заменяются.

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
$env:CARGO_NET_OFFLINE = 'true'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) ('target\ramfs-build-' + (Get-Date -Format 'yyyyMMdd-HHmmssfff'))
if (Test-Path -LiteralPath $env:CARGO_TARGET_DIR) { throw 'Выберите новый путь для сборки' }
cargo check --offline --locked
if ($LASTEXITCODE) { throw 'cargo check failed' }
cargo bootimage
if ($LASTEXITCODE) { throw 'ordinary build failed' }
$image = Join-Path $env:CARGO_TARGET_DIR 'x86_64-blog_os\debug\bootimage-blog_os.bin'
Get-FileHash -LiteralPath $image -Algorithm SHA256
cargo bootimage --features qemu-power
if ($LASTEXITCODE) { throw 'qemu-power build failed' }
Get-FileHash -LiteralPath $image -Algorithm SHA256
~~~

Оба профиля пишут в один путь текущей сборки: снимайте хеш сразу после каждого. Для демонстрации предназначен второй профиль. Не копируйте сборку поверх `demo/*.bin`; бинарное совпадение между разными средами не гарантируется. Полный изолированный прогон обоих профилей — в [командах проверки](#проверка-в-изолированных-вм); критерии RAMFS — в [реестре](docs/tasks/ramfs/README.md#порядок-приёмки).

### Проверка в изолированных ВМ

Из корня репозитория в PowerShell. Нужен Python 3 в PATH. На исходниках OS-43 и новее проверяются оба профиля; для старой ветки без `qemu-power` оставьте только `$profiles = @('default')`. Параметры `-snapshot -nic none` получает каждая тестовая QEMU, а не rustdoc. Runner подменяется только для одного вызова Cargo; файлы конфигурации не меняются. Первая ошибка останавливает прогон, SHA каждого образа печатается до следующей сборки.

~~~powershell
. .\env.ps1
$env:CARGO_NET_OFFLINE = 'true'
$profiles = @('default', 'qemu-power')
@'
import hashlib, json, os, pathlib, subprocess, sys

runner = ['python', '-c', "import subprocess,sys;sys.exit(subprocess.call(['bootimage','runner',*sys.argv[1:],'-snapshot','-nic','none']))"]
config = 'target.x86_64-blog_os.runner=' + json.dumps(runner)
image = pathlib.Path(os.environ.get('CARGO_TARGET_DIR', 'target')) / 'x86_64-blog_os/debug/bootimage-blog_os.bin'
for profile in sys.argv[1:]:
    feature = [] if profile == 'default' else ['--features', 'qemu-power']
    subprocess.run(['cargo', 'check', '--offline', '--locked', *feature], check=True)
    subprocess.run(['cargo', '--config', config, 'test', '--offline', '--locked', *feature], check=True)
    subprocess.run(['cargo', 'bootimage', *feature], check=True)
    print(profile, hashlib.sha256(image.read_bytes()).hexdigest().upper(), flush=True)
subprocess.run(['git', 'diff', '--check'], check=True)
'@ | python - @profiles
if ($LASTEXITCODE -ne 0) { throw 'Проверка SadulOS не прошла; см. первую ошибку выше.' }
~~~

**Итоги двух этапов:** OS-35–44 — совместимый терминал с 19 командами и отдельным образом ([протокол](docs/tasks/terminal/CHECKS.md#os-44)); OS-45–52 — семь файловых команд и RAMFS, 99/99 тестов в каждом из двух профилей, работа через PS/2/VGA на 128 и 256 МиБ ([проверка](docs/tasks/ramfs/CHECKS.md#os-51) · [выпуск](docs/tasks/ramfs/CHECKS.md#os-52)). Команды и хранение реализованы в `src/shell/` и `src/ramfs.rs`; источник учебного ядра и лицензии сохранены ниже.

## Запуск терминала OS-44 без сборки

Откройте **новый PowerShell** на подготовленном ПК. Образ уже собран с профилем `qemu-power`; Cargo для показа не нужен:

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
Get-FileHash -LiteralPath .\demo\terminal.bin -Algorithm SHA256
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=demo/terminal.bin" -snapshot -nic none
~~~

Для 256 МиБ измените только `-m 128M` на `-m 256M`. Локальный `demo/terminal.bin`: **983552 байта**, SHA256 `30CE475B552678E53A380E0007A880F61CEC7ADA3EFA0F1423BDB7479123FF9B`. Проверенный исходный код: `b07249f1976798a2bb46699bfffe49cfb60fe672`. Образ не хранится в Git. Обычная сборка без `qemu-power` не управляет питанием; профиль выпуска проверен только в отдельной гостевой QEMU PC/TCG, i440fx/PIIX4 с ACPI. Не запускайте его на физическом ПК.

**Что нового.** Сохранились меню и три приложения, а у Terminal теперь 19 команд вместо семи:

| Группа | Команды |
|---|---|
| Базовые | `help`, `echo`, `clear`, `about`, `ticks`, `mem`, `history` |
| Система | `ver`, `uptime`, `cpu`, `sysinfo`, `date`, `time` |
| Интерфейс | `calc`, `menu`, `color`, `neofetch` |
| Только гостевая ВМ | `reboot`, `shutdown` |

Enter открывает Terminal. Пример: `ver` → `neofetch` → `help calc` → `calc 6*7` → `color 0a` → `uptime` → `menu`. Откройте System Info и сравните память с `mem`; вернитесь в Terminal и выполните `history`, затем `color` для исходной палитры. Стрелки ←/→ перемещают курсор по строке (72 печатных ASCII), ↑/↓ перебирают историю (8 записей) и возвращают черновик. Tab дополняет имя команды или перечисляет варианты. После выключения или перезагрузки история пропадает. Файловой системы в этом выпуске ещё нет.

[Карточки терминала](docs/tasks/terminal/README.md) · [Протокол выпуска и проверок](docs/tasks/terminal/CHECKS.md#os-44).

## Предыдущий рабочий стол OS-27–34 без сборки

На подготовленном ПК откройте PowerShell в корне репозитория. Чтобы загрузить **исправленное меню** после повторного аудита OS-27–OS-34:

~~~powershell
. .\env.ps1
qemu-system-x86_64 -m 128M -drive "format=raw,file=demo/desktop-fixed.bin" -snapshot -nic none
~~~

Локальный `demo/desktop-fixed.bin`: **876032 байт**, SHA256 `96798290B85AA02759F1DEC6177D89B60186184EA9FFF3147F2056E3C467B714`. Проверка: `Get-FileHash demo/desktop-fixed.bin -Algorithm SHA256`. Образ не хранится в Git. Параметр `-snapshot` оставляет файл неизменным, `-nic none` отключает виртуальную сеть.

| Экран | Клавиши |
|---|---|
| Меню | ↑ / ↓ меняют выбор по кругу, Enter открывает приложение. Выбран Terminal. |
| Terminal | Ввод, Backspace и Enter. Esc закрывает терминал: черновик исчезает, история выполненных команд остаётся. |
| Calculator | Два неотрицательных десятичных i32 и один оператор `+ - * /`; пробелы вокруг токенов. До 24 символов, Backspace исправляет, Enter считает. После ответа или ошибки цифра начинает новый пример. |
| System Info | При входе и по R/r обновляются тики; объём доступной при загрузке памяти и число регионов берутся из той же карты, что и у `mem`. |

Esc возвращает к прежнему пункту; в меню Esc ничего не меняет. Интерфейс — ASCII в VGA 80×25, раскладка US, одно полноэкранное приложение или окно за раз. Мыши, дискового сохранения и фонового обновления нет.

**Показ примерно на минуту.** Откройте Terminal, выполните `echo hello` и `mem`. Через Esc вернитесь к меню, выберите Calculator: `12+30` → 42, `1/0` → ошибка, `6*7` → 42. Вернитесь, выберите System Info, сравните MiB с `mem`; через секунду нажмите R и покажите рост Ticks. Нажмите Esc, затем ↓ и Enter: откроется Terminal. Выполните `history`: там команды терминала, но ни одного выражения. [Реестр и сценарий](docs/tasks/desktop/README.md) · [Протокол измерений](docs/tasks/desktop/CHECKS.md).

### Архивный рабочий стол OS-34

Исходный выпуск **не заменён**: `demo/desktop.bin`, 875520 байт, SHA256 `5AA5ADBFCEDD15E76CB130AF501AAA7F7619A69021D9C65491DB7D10320E1CE0`. Для сравнения загрузите его отдельно, закрыв предыдущий QEMU:

~~~powershell
. .\env.ps1
qemu-system-x86_64 -m 128M -drive "format=raw,file=demo/desktop.bin" -snapshot -nic none
~~~

В архивном меню мог мигать аппаратный курсор в левом верхнем углу. В первичном образе выше он скрыт; программный маркер калькулятора сохранён. [Что проверялось после исправления](docs/tasks/desktop/CHECKS.md#desktop-audit).

## Запуск прежней консоли без сборки

На том же ПК, из корня репозитория в PowerShell:

~~~powershell
. .\env.ps1
qemu-system-x86_64 -m 128M -drive "format=raw,file=demo/kernel.bin" -snapshot -nic none
~~~

Первый выпуск сразу показывает `os> `, без меню. Сохранённый `demo/kernel.bin`: 845824 байта, SHA256 `08F5C55A4254FF19F161603E61649C42E431B870FAD890AD4537153E025277BA`. Для запуска с 256 МиБ закройте предыдущее окно и замените `-m 128M` на `-m 256M`.

## Сборка из исходников

Для терминала OS-44 используйте локальную ветку `feature/os-44-terminal-release` и `cargo bootimage --features qemu-power` после загрузки окружения с `CARGO_NET_OFFLINE=true`. Не копируйте сборку поверх сохранённого выпуска. Проверки обоих профилей описаны в [протоколе терминала](docs/tasks/terminal/CHECKS.md#os-44).

Исправленные исходники прежнего рабочего стола — в локальной ветке `fix/desktop-audit-os27-34`, созданной от `94524efea42a3cda32e8033f3a43ea145de6925f`. Для архивного выпуска OS-34 проверен код `fbab2c440416a2c3452c18de9cb3b667895cba29`; сам коммит OS-34 менял только документацию.

Проверенная среда Windows x86_64 GNU: `rustc 1.103.0-nightly (1e69bab43 2026-12-19)`, `cargo 1.103.0-nightly (27b02cce6 2026-12-18)`, `bootimage 0.10.5`, `QEMU 11.2.0 (v11.2.0-12142-g6a538989ad)`. Образ загружается в x86_64 QEMU с BIOS; другие платформы не проверены.

Для тестирования и сборки прежнего рабочего стола выполните [проверку в изолированных ВМ](#проверка-в-изолированных-вм) из его корня с `$profiles = @('default')`.

Сборка создаёт `target/x86_64-blog_os/debug/bootimage-blog_os.bin`; она не заменяет ни один сохранённый образ в `demo/`. `env.ps1` добавляет локальные инструменты в текущую сессию. Для сборки на другой машине нужны ночной Rust с компонентами `rust-src` и `llvm-tools-preview`, компоновщик, `bootimage` и QEMU; для офлайн-сборки также нужен заполненный кэш зависимостей. Не копируйте результат сборки поверх сохранённых образов в `demo/`. Команды повторяют процедуру, но совпадение бинарного хеша на другой машине не гарантируется. У рабочего стола прошли 60 тестов (52 библиотечных и 8 остальных), включая все 48 исходных проверок прежней версии.

## Команды и ограничения прежнего рабочего стола и консоли

`help` показывает ровно: `help echo clear about ticks mem history`.

| Команда | Действие |
|---|---|
| `help` | Список доступных команд |
| `echo hello` | Вывод аргумента с сохранением внутренних пробелов |
| `clear` | Очистка экрана и новое приглашение; историю не стирает |
| `about` | Сведения о проекте и учебной базе |
| `ticks` | Число обработанных прерываний таймера с запуска, не секунды |
| `mem` | Число областей Usable при загрузке, размер в байтах и целых МиБ; не вся ОЗУ и не остаток кучи |
| `history` | До восьми последних непустых команд, от старой к новой; сама `history` не сохраняется |

Раскладка US, максимум 72 печатных символа ASCII. История только в ОЗУ до перезагрузки, без стрелок и сохранения на диск. Пользовательских процессов, системных вызовов, файловой системы и сетевого стека нет.

Проверки ввода использовали гостевые события QMP, а не физический фокус окна Windows. Без потерь проверен заданный темп ввода; более быстрый ввод не гарантирован. Подробнее в [проверке консоли под нагрузкой](docs/tasks/console/OS-15_SHELL_CHECK.md).

## Учебная база и доработки

Основа — [Philipp Oppermann, Writing an OS in Rust](https://os.phil-opp.com/), ветка [post-12](https://github.com/phil-opp/blog_os/tree/cc04789ff4afb1878ec9190373924282c6b95c81), закреплённый коммит `cc04789ff4afb1878ec9190373924282c6b95c81`. Имя пакета `blog_os` сохранено. [OPS Class](https://ops-class.org/asst/overview/) использовался как учебный материал.

| Из учебной базы | Добавлено в SadulOS |
|---|---|
| Загрузчик и вывод текста через VGA | Заголовок, приглашение, стирание символа и очистка экрана |
| IRQ таймера и клавиатуры | Счётчик тиков без вывода из IRQ0, команда `ticks` |
| Карта памяти, страничная адресация и куча | Сводка карты памяти при загрузке и команда `mem` |
| Асинхронный исполнитель и очередь скан-кодов | Одна задача ввода направляет нажатие активному экрану: меню, терминалу, калькулятору или сведениям о системе. Консоль сохраняет редактор, команды и историю |
| Исходные модульные и интеграционные тесты | Дополнительные модульные тесты и проверки консоли и сохранённого образа в QEMU |

Код исходной ветки распространяется по [MIT](LICENSE-MIT) или [Apache-2.0](LICENSE-APACHE) на выбор. Если явно не оговорено иное, предоставляемые в проект изменения распространяются на тех же условиях.

## Разработка

- [Схема выполнения](docs/tasks/EXECUTION_SCHEME.md) — зависимости и условия перехода между этапами.
- [Работа с задачей](docs/tasks/IMPLEMENTATION_GUIDE.md) — тесты, ветки и проверка изменений.
- [Карта исходников](docs/tasks/KERNEL_BASELINE.md) — запуск, обработчики, память и границы модулей.
