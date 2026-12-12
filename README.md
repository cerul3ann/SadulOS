# SadulOS · учебная ОС на Rust

**x86_64 · BIOS · VGA 80×25 · QEMU**

Ядро загружается с дискового образа и работает без стандартной библиотеки Rust. Рабочий стол актуального выпуска предлагает Terminal, Calculator, System Info, Task Manager и File Manager; один текстовый Editor открывается из Terminal или File Manager. В консоли можно проследить путь нажатия клавиши до команды и посмотреть, как объём ОЗУ виртуальной машины влияет на карту памяти.

[Исторический рабочий стол и сценарий показа](docs/tasks/desktop/README.md) · [Протокол испытаний](docs/tasks/desktop/CHECKS.md) · [Архитектура первого этапа](docs/tasks/KERNEL_BASELINE.md) · [Задачи прежней консоли](docs/tasks/README.md)


> **Повторный аудит:** [протокол исправлений](docs/tasks/AUDIT_FIX_CHECKS.md). Готовые образы привязаны к своим исходникам и не обновляются автоматически при изменении кода. Семь архивных образов `demo/baseline.bin`, `demo/kernel.bin`, `demo/desktop.bin`, `demo/desktop-fixed.bin`, `demo/terminal.bin`, `demo/ramfs.bin` и `demo/runtime.bin` созданы до [FIX-IRQ1](docs/tasks/runtime/CHECKS.md#fix-irq1): не содержат исправления блокировки при переполнении старой очереди клавиатуры. Используйте их только для исторического сравнения, без нагрузочного ввода. `demo/editor.bin` и `demo/files.bin` содержат FIX-IRQ1. Все девять сохранённых файлов оставляются неизменными. Исторические команды и результаты в CHECKS.md отражают соответствующую версию, а не инструкцию актуального запуска: не повторяйте старый прямой `cargo test`, команды установки или копирования поверх готового образа. Для текущей проверки используйте [единый изолированный блок](#проверка-в-изолированных-вм).

## Выпуск OS-77: файловый менеджер

Актуальный локальный выпуск этапа 7. Пять пунктов меню в порядке **Terminal, Calculator, System Info, Task Manager, File Manager**. Editor открывается из Terminal командой `edit NAME` или по Enter на выбранном файле в File Manager; это одно и то же окно редактирования на одной RAMFS, не отдельное приложение меню или задача. Исправление клавиатурной очереди [FIX-IRQ1](docs/tasks/runtime/CHECKS.md#fix-irq1) входит в актуальный образ.

### Запуск OS-77 без сборки

Откройте **новый PowerShell** на подготовленном ПК. Нужен локальный файл `demo/files.bin` и QEMU; Cargo не нужен.

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
Get-FileHash -LiteralPath '.\demo\files.bin' -Algorithm SHA256
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=demo/files.bin" -snapshot -nic none
~~~

Для 256 МиБ измените только `-m 128M` на `-m 256M`. Проверенный файл — **1070080 байт**, SHA256 `6C5139D67D8AF80AF024909EBD78C1ABBA2931AE501CFC50DDB8D57C174D168B`, профиль `qemu-power`, исходники принятого OS-76 `6f1f7b14470cc2b3ef4f09efab48e68a77536b40`. Это SHA исходников сборки, не SHA последующего документационного коммита выпуска. Образ локален, игнорируется Git, восемь предшествующих образов не перезаписывались. [Протокол выпуска](docs/tasks/file-manager/CHECKS.md#os-77) · [Реестр этапа](docs/tasks/file-manager/README.md).

Этот образ предназначен только для изолированной QEMU PC/TCG (i440fx/PIIX4, ACPI). При каждом запуске сохраняйте `-snapshot -nic none`. Команды `reboot` и `shutdown` вводятся **только внутри SadulOS**; default-профиль возвращает Unavailable. Не запускайте образ на физическом ПК.

### Короткий показ OS-77

1. После загрузки выбран Terminal. Нажмите ↑ и Enter: File Manager пуст.
2. F2 → `hello.txt` → Enter создаёт пустой файл. Enter ещё раз открывает его в Editor. Наберите `Hello SadulOS!` (14 байт), нажмите F2 (SAVED), Esc возвращает выбранный файл в список.
3. F5 → `copy.txt` → Enter создаёт независимую копию. На выбранной копии F6 → `demo.txt` → Enter переименовывает её.
4. Home выбирает hello.txt. F8 → N отменяет удаление: остаются оба файла. Снова F8 → Y удаляет только hello.txt; новым выбранным становится demo.txt.
5. Esc → ↓ → Enter открывает Terminal. Выполните `dir` и `type demo.txt`. Один файл demo.txt, ровно 14 байт; текст Hello SadulOS!
6. Выполните `ps` дважды с паузой в несколько секунд. ID и имена двух задач совпадают, POLLS у clock растёт. Esc от Terminal → ↑ выделяет File Manager, **↑ ещё раз** — Task Manager, Enter открывает его; R обновляет строки, Esc возвращает выбор. Calculator и System Info остаются в меню.

### Управление File Manager и Editor

| Клавиши в списке | Действие |
|---|---|
| ↑ / ↓, Home / End | Выбор с остановкой у края / первая или последняя запись |
| Enter | Открыть выбранный существующий файл в Editor |
| F2 | Создать пустой файл: имя → Enter |
| F5 / F6 | Копировать / переименовать выбранный файл под новым именем |
| F8 | Подтверждение удаления с полным именем файла, Delete? Y/N |
| Esc | Меню с сохранённым выбором File Manager |

При входе из меню каталог обновляется, выбран первый файл или None, если пусто. Пустой список принимает F2 и Esc; Enter/F5/F6/F8 не действуют без файла. Создание, копирование и переименование выбирают результат; после удаления выбирается следующая запись на той же позиции, при удалении последней — предыдущая, при пустом каталоге — None. Ввод имени: printable ASCII, максимум 24 байта, Backspace исправляет, Enter подтверждает, Esc отменяет. Лишний 25-й символ отклоняется с Name too long и блокирует Enter: первый Backspace явно отменяет отклонённую попытку, следующие редактируют принятый текст. Совпадающее имя не перезаписывается (в том числе с другим регистром); ошибки отображаются в окне. При подтверждении удаления только Y/y удаляет показанный файл; N/n или Esc отменяет, другие клавиши игнорируются. Повтор Y/y вне диалога не удаляет соседние файлы. Esc обрабатывает один активный уровень за нажатие.

| Клавиши в Editor | Действие |
|---|---|
| Печатный ASCII | Вставка символа в текущую позицию |
| ← → ↑ ↓, Home / End | Навигация; Home/End — начало/конец текущей визуальной строки |
| Backspace / Delete | Удалить слева / под курсором |
| F2 | Сохранить в той же RAMFS и остаться в Editor; ошибка не закрывает окно |
| Esc | Чистый документ закрывается, грязный показывает Discard changes? Y/N |
| Y / N / Esc в подтверждении | Y отбросить несохранённый черновик и закрыть; N или Esc продолжить, остальные клавиши игнорируются |
| Enter / Tab | Игнорируются |

При закрытии Editor, открытого из File Manager, возвращается свежий список с выделенным тем же файлом; при `edit NAME` восстанавливается Terminal с одним приглашением и прежней палитрой. GUI-операции не добавляют команды в историю. `edit NAME` отсутствующего файла создаёт черновик NEW; до F2 файл не появляется в RAMFS. File Manager F2 создаёт реальную пустую запись сразу после успешного Enter. F2 в Editor повторно обновляет существующий файл, не создавая дубликат.

### Ограничения и фактические задачи

- Одна плоская RAMFS: не более16 файлов ×512 байт, максимум8192 байта текста; имена1–24 байта, первый символ ASCII-буква или цифра, остальные также `.`, `-`, `_`; поиск без учёта регистра, исходное написание сохраняется. Копии независимы, при полном каталоге создание/копирование нового файла отклоняются, переименование на свободное имя и запись существующего допустимы.
- Файлы — последовательности печатных ASCII. RAMFS хранит точные байты, Editor сохраняет в том числе начальные, конечные и внутренние пробелы. Команда Terminal `write NAME [TEXT]` удаляет внешние буквальные пробелы аргумента TEXT, сохраняет внутренние; без текста очищает файл. Editor показывает 9 строк по64 с EOF после512, визуальные переносы не добавляют CR/LF, 513-й символ отклоняется (Full). Terminal-команда до72 символов, `type` показывает весь текст визуальными строками по80. История до восьми последних непустых отправленных команд кроме `history` сохраняется при переходах, `edit NAME` в Terminal записывается один раз, текст файла — нет. Все данные RAMFS и история уничтожаются при завершении QEMU/гостевом reboot.
- Две настоящие cooperative Future `desktop` и `clock`, ready slots до100 с коалесцирующими уведомлениями; `ps` и Task Manager показывают свежие снимки из одного реестра реальных задач (ID, NAME, STATE, POLLS), окно до10 строк. POLLS — вызовы Future::poll, а не проценты CPU или PID процессов. Часы обновляются примерно раз в секунду, 19 PIT ticks на интервал; обновление статических окон и диалогов меняет только 8 ячеек верхней панели, Terminal сохраняет ввод/курсор/цвет.
- VGA 80×25, одна панель, клавиатура PS/2, существующий кооперативный executor, нет вытеснения, остановки задач, отдельного процесса Editor, мыши, сети, дисковой FS/подкаталогов или фоновых записей. Измеренные guest размеры: FileList592 B, EditorBuffer1048 B, EditorSession1080 B, Desktop1192 B, Shell888 B, desktop Future2200 B, clock Future56 B (вложенные размеры не суммировать); heap102400 B, [проверки отображённого стека](docs/tasks/editor/CHECKS.md#os-68) не являются worst-case high-water. Проверено QEMU 128/256 МиБ, не физическое оборудование; произвольная внешняя частота PS/2 без потерь не гарантируется.

### Все 28 команд OS-77

| Группа | Команды |
|---|---|
| Базовые | `help`, `echo`, `clear`, `about`, `ticks`, `mem`, `history` |
| Система | `ver`, `uptime`, `cpu`, `sysinfo`, `date`, `time`, `ps` |
| Интерфейс | `calc`, `menu`, `color`, `neofetch` |
| Питание гостя (qemu-power) | `reboot`, `shutdown` |
| Файлы в RAM | `dir`, `touch`, `write`, `type`, `del`, `rename`, `copy`, `edit` |

`help NAME` открывает отдельную справку. Tab в Terminal дополняет имя команды. Все 28 тем проверены по отдельности, [OS-76](docs/tasks/file-manager/CHECKS.md#os-76) включает 20 циклов операций File Manager/Editor и отдельный reboot в каждой конфигурации памяти.

### Сборка из исходников OS-77 (не нужна для готового образа)

На подготовленном Windows-ПК с уже имеющимися Rust nightly, rust-src, llvm-tools-preview, bootimage, QEMU, Python и заполненным офлайн-кэшем используйте принятые исходники OS-76 либо локальную ветку выпуска `feature/os-77-file-manager-release` с тем же рабочим кодом. Новый отдельный target сохраняет предыдущие сборки и файлы demo.

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
$env:CARGO_NET_OFFLINE = 'true'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) ('target\files-build-' + (Get-Date -Format 'yyyyMMdd-HHmmssfff'))
if (Test-Path -LiteralPath $env:CARGO_TARGET_DIR) { throw 'Выберите новый путь для сборки' }
cargo check --offline --locked
if ($LASTEXITCODE) { throw 'cargo check failed' }
cargo bootimage
if ($LASTEXITCODE) { throw 'ordinary build failed' }
$image = Join-Path $env:CARGO_TARGET_DIR 'x86_64-blog_os\debug\bootimage-blog_os.bin'
Get-FileHash -LiteralPath $image -Algorithm SHA256
cargo check --offline --locked --features qemu-power
if ($LASTEXITCODE) { throw 'qemu-power check failed' }
cargo bootimage --features qemu-power
if ($LASTEXITCODE) { throw 'qemu-power build failed' }
Get-FileHash -LiteralPath $image -Algorithm SHA256
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=$image" -snapshot -nic none
~~~

Default: 1067008 байт, SHA256 `685743DB43657CD990E790E04102053DC4E32DC9055729E31CB5153D091C63DC`; power:1070080 байт, SHA выше. Хеш default снимается до следующей сборки в том же target. Полный [изолированный блок двух профилей](#проверка-в-изолированных-вм) в отдельном свежем CARGO_TARGET_DIR: **173/173** тестов в каждом профиле, actual main/guest reboot/shutdown 128/256 и независимая проверка — [CHECKS.md](docs/tasks/file-manager/CHECKS.md#os-77). Не копируйте поверх существующего файла demo. Бинарное совпадение между другими средами сборки не гарантируется.

Следующие разделы — **исторические выпуски OS-69, OS-62 и старше**. Их текст, навигация, команды и SHA относятся только к указанным образам, не к актуальному OS-77; слово «актуальный» ниже обозначает выпуск на момент его публикации. `demo/editor.bin` (с FIX-IRQ1) и `demo/runtime.bin` (без FIX-IRQ1) запускаются отдельно по своим инструкциям и оставлены неизменными.

## Выпуск OS-69: текстовый редактор

Актуальный локальный выпуск шестого этапа. Четыре пункта меню: **Terminal, Calculator, System Info, Task Manager**; Editor открывается из Terminal командой `edit NAME`, не является пятым пунктом меню и не создаёт отдельную задачу. 28 команд, две настоящие кооперативные Future `desktop` и `clock`. Исправление клавиатурной очереди [FIX-IRQ1](docs/tasks/runtime/CHECKS.md#fix-irq1) входит в этот образ. Исторический `demo/runtime.bin` оставлен без перезаписи и не содержит исправление.

### Запуск OS-69 без сборки

Откройте **новый PowerShell** на подготовленном ПК. Нужен локальный файл `demo/editor.bin` и QEMU; Cargo запускать не надо:

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
Get-FileHash -LiteralPath '.\demo\editor.bin' -Algorithm SHA256
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=demo/editor.bin" -snapshot -nic none
~~~

Для 256 МиБ измените только `-m 128M` на `-m 256M`. Проверенный файл **1035776 байт**, SHA256 `8321F52D6D570478ACE0AE12E7EBB8378E7637FEEDCAEFEB9AD1BDE08FA916FC`, профиль `qemu-power`, исходники принятого OS-68 `89573752e5002a80024d8a12a180b80ec28fca05`. Образ локален, игнорируется Git; все семь прежних образов сохранились без изменений. [Протокол выпуска](docs/tasks/editor/CHECKS.md#os-69) · [Реестр этапа](docs/tasks/editor/README.md).

Этот образ предназначен только для изолированной QEMU PC/TCG (i440fx/PIIX4, ACPI). `-snapshot -nic none` сохраняются при каждом запуске. `reboot` и `shutdown` выполняются **внутри гостя SadulOS**, не в PowerShell. Default-профиль не управляет питанием, команда возвращает Unavailable.

### Короткий показ OS-69

1. В меню выбран Terminal. Нажмите Enter, введите `help edit` и `edit demo.txt`. В окне Editor наберите `Hello SadulOS!`, нажмите F2 (SAVED), затем Esc. Приглашение Terminal восстановится.
2. Выполните `dir` и `type DEMO.txt`: один файл demo.txt, ровно 14 байт, текст Hello SadulOS!.
3. Снова откройте `edit DEMO.TXT`, имя остаётся demo.txt. Нажмите End и добавьте символ x. Нажмите Esc: появится Discard changes? Y/N. N или Esc возвращают к редактированию без изменения черновика; затем Esc и Y закрывают окно, отбрасывая только несохранённый x. Повторите `type demo.txt` и `dir`: исходный сохранённый текст и 14 байт.
4. Выполните `ps` дважды с паузой в несколько секунд. ID и имена двух задач остаются теми же, POLLS у clock растёт. Esc из Terminal возвращает меню, ↑ выделяет Task Manager, Enter открывает его; сравните ID/имена с ps, дождитесь живых счётчиков, R обновляет список, Esc возвращает выбор. Calculator и System Info доступны как прежде.
5. В отдельной ВМ выполните сохранение, затем гостевой `reboot`: новая загрузка, `dir` показывает Files: 0  Bytes: 0. В другой изолированной ВМ `shutdown` выключает только гостя.

### Управление Editor и пределы

| Клавиши | Действие |
|---|---|
| Печатный ASCII | Вставка символа в текущую позицию |
| ← → ↑ ↓ | Перемещение курсора по байтам или визуальным строкам |
| Home / End | Начало и последняя допустимая позиция текущей строки (EOF, если он в строке) |
| Backspace / Delete | Удаление слева / под курсором |
| F2 | Сохранить в существующей RAMFS, остаться в Editor; создать даже пустой NEW; отказ не закрывает окно и не меняет каталог |
| Esc | Чистый документ закрывается без записи; грязный — Discard changes? Y/N |
| Y / N / Esc при подтверждении | Y отбросить несохранённые изменения и закрыть; N или Esc продолжить, остальные клавиши игнорируются |
| Enter / Tab | Игнорируются в редакторе |

Текст хранится единственной последовательностью печатных ASCII-байтов, включая крайние и внутренние пробелы. Визуальный перенос каждые 64 символа действует только на VGA: девять строк по 64 клетки включают позицию EOF после 512 байт, переносы не добавляются в файл. Счётчик 0/512…512/512; 513-й символ отклоняется (Full). Программный курсор меняет фон, аппаратный скрыт. NEW, MODIFIED, SAVED или реальная ошибка отображаются в строке состояния. Часы в Editor и диалоге меняют только восемь клеток верхней панели.

Имя файла 1–24 байта, первое — ASCII-буква или цифра, далее допустимы также `.`, `-`, `_`; поиск без учёта регистра, сохраняется исходное написание. Один плоский RAMFS: 16 файлов × 512 байт, 8192 байта максимального содержимого. Команда Terminal по-прежнему не длиннее 72 символов, `edit NAME` позволяет заполнить файл до 512, `type` выводит весь файл, визуально переносит строки по 80 клеток. До первого F2 нового документа в каталоге нет. Повторный F2 не добавляет дубликат, замена существующего файла возможна при заполненном каталоге, создание семнадцатого отклоняется без мутации, черновик остаётся в Editor. Автоматического сохранения, подкаталогов, дискового драйвера, сети и второго RAMFS нет.

### Все 28 команд OS-69

| Назначение | Команды |
|---|---|
| Базовые | `help`, `echo`, `clear`, `about`, `ticks`, `mem`, `history` |
| Система | `ver`, `uptime`, `cpu`, `sysinfo`, `date`, `time`, `ps` |
| Интерфейс | `calc`, `menu`, `color`, `neofetch` |
| Питание гостя (qemu-power) | `reboot`, `shutdown` |
| Файлы в RAM | `dir`, `touch`, `write`, `type`, `del`, `rename`, `copy`, `edit` |

`help NAME` показывает отдельную справку; Tab в Terminal дополняет имя команды. Сохраняются палитра и до восьми последних непустых отправленных команд кроме `history`, редактор записывает в историю один вызов edit, а не содержимое файла. Esc/переходы между окнами сохраняют RAMFS и историю; reboot, shutdown и закрытие QEMU уничтожают данные. POLLS в ps/Task Manager — фактические вызовы Future::poll, а не проценты CPU или PID процессов. Снимок ограничен 100 задачами (окно до 10 строк); живых задач ровно две. Подтверждённое исправление IRQ1 не гарантирует безграничного burst без потерь.

### Сборка и запуск редактора из исходников

При необходимости используйте принятые исходники OS-68 или локальную ветку выпуска `feature/os-69-editor-release` с тем же рабочим кодом. На подготовленном Windows-ПК нужны уже имеющиеся Rust nightly, rust-src, llvm-tools-preview, bootimage, QEMU, Python и заполненный офлайн-кэш зависимостей. Из корня репозитория в новом PowerShell (не менять сохранённые образы):

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
$env:CARGO_NET_OFFLINE = 'true'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) ('target\editor-build-' + (Get-Date -Format 'yyyyMMdd-HHmmssfff'))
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
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=$image" -snapshot -nic none
~~~

Оба профиля пишут в один путь текущей сборки, поэтому хеш default снимается до второй сборки. Default: 1032704 байта, SHA256 `9E09C8B92731D495A1C174CADE23B6D5459ACA281572C7A79BF62249A3BCDC01`. Power: 1035776 байт, SHA выше. Не копируйте поверх существующего файла demo. Полный [изолированный блок двух профилей](#проверка-в-изолированных-вм) проверен в свежих каталогах, 158 тестов в каждом; реальная регрессия включая 512 байт, 20 циклов, 17-й файл и reboot описана [в OS-68](docs/tasks/editor/CHECKS.md#os-68). Фактический EditorBuffer1048 B, EditorSession1080 B, Desktop1192 B, Shell888 B, desktop Future2200 B/clock56 B измерены в гостевом тесте (размеры вложены, не суммировать); 2 МиБ отображённого стека с guard, read-only выборки RSP подтвердили запас, но не полный worst-case stack high-water. Не обещается двоичное совпадение между другими средами сборки.

Следующие разделы — **исторические выпуски OS-62 и старше**; их команды, ограничения и SHA относятся к указанным образам, не к актуальному OS-69.

## Выпуск OS-62: кооперативные задачи и живые часы

**Важно:** после выпуска OS-62 отдельный аудит обнаружил потенциальную блокировку IRQ1 при насыщении старой очереди скан-кодов и прерывании потребителя между захватом и освобождением слота. Это обнаружено статически; обычный проверенный ввод зависания не показал. Исправление [FIX-IRQ1](docs/tasks/runtime/CHECKS.md#fix-irq1) применяется к текущим исходникам и вновь собранному образу; исторический `demo/runtime.bin` оставлен без перезаписи и **не содержит это исправление**.

Локальный выпуск пятого этапа: четыре пункта меню **Terminal, Calculator, System Info, Task Manager**, 27 команд Terminal, две настоящие задачи `desktop` и `clock`. Верхняя панель Menu и окон обновляет HH:MM:SS даже без клавиш. Команда `ps` и окно Task Manager показывают один и тот же источник статистики задач: ID, имя, состояние Ready/Running/Waiting и число вызовов Future::poll (POLLS). Это не процессы, не PID приложений и не проценты загрузки CPU; остановки задач нет. Диспетчер показывает до 10 строк из ограниченного снимка с общим количеством.

### Запуск OS-62 без сборки

Откройте **новый PowerShell** на подготовленном ПК. Нужны QEMU и локальный файл `demo/runtime.bin`; Cargo запускать не надо:

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
Get-FileHash -LiteralPath '.\demo\runtime.bin' -Algorithm SHA256
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=demo/runtime.bin" -snapshot -nic none
~~~

Для 256 МиБ измените только `-m 128M` на `-m 256M`. Проверенный файл: **1046016 байт**, SHA256 `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7`, профиль `qemu-power`, исходники принятого OS-61 `6df4548575b73d76beadcd46bfa292bd330fb3be`. Файл игнорируется Git и хранится локально; прежние образы не заменены. Полный блок двух профилей [ниже](#проверка-в-изолированных-вм) выполнен в новом CARGO_TARGET_DIR (125 проверок в каждом), [протокол выпуска](docs/tasks/runtime/CHECKS.md#os-62) и [реестр этапа](docs/tasks/runtime/README.md).

Этот образ предназначен только для изолированной QEMU PC/TCG (i440fx/PIIX4, ACPI). `-snapshot -nic none` сохраняются в каждом запуске. `reboot` и `shutdown` — гостевые команды SadulOS, не команды PowerShell; обычный профиль default недоступное питание отклоняет.

### Короткий показ OS-62

1. Без ввода дождитесь, как меняется время в верхней панели. В выделенном Terminal нажмите Enter, введите `help` и `ps`. Повторите `ps` через несколько секунд: видны те же desktop/clock, счётчик clock растёт.
2. Внутри Terminal выполните по одной строке:

~~~text
touch hello.txt
write hello.txt Hello SadulOS!
type hello.txt
dir
~~~

3. Esc возвращает меню к Terminal. Нажмите ↑ (выбран Task Manager), Enter. Сравните ID/имена с `ps`; счётчики меняются без клавиш, R обновляет снимок вручную. Esc возвращает к выбранному Task Manager.
4. Нажмите ↓ (Terminal), Enter, повторите `type hello.txt` и `dir`: тот же текст Hello SadulOS!, один файл 14 байт. Calculator и System Info остаются доступны из меню.
5. В отдельной изолированной ВМ создайте файл и выполните гостевой `reboot`; после повторной загрузки `dir` покажет Files: 0  Bytes: 0. В другой ВМ команда `shutdown` завершает только гостя. RAMFS непостоянна: Esc и переходы по окнам сохраняют файлы/историю, reboot/shutdown/закрытие гостя — нет.

### Кооперативное выполнение

После инициализации кучи исполнитель запускает две именованные Future: desktop владеет экраном и вводом, clock читает RTC в обычном контексте задачи при старте и примерно раз в секунду (19 PIT ticks). IRQ0 только увеличивает счётчик тиков и подтверждает прерывание; IRQ1 исторического OS-62 передаёт scancode в ограниченную ArrayQueue; описанный выше риск ожидания при насыщении относится к сохранённому выпуску. Исполнитель ограничен 100 живыми слотами с атомарным ready-флагом и поколением, повторные wake объединяются; устаревшие Waker не пробуждают новую задачу в переиспользованном слоте. Ограниченный справедливый проход poll обрабатывает каждую готовую Future не более одного раза, а при простое используется проверка готовности/срока и `hlt`.

В исправленных исходниках FIX-IRQ1 очередь клавиатуры — одноядерное SPSC-кольцо из 101 атомарной ячейки ёмкостью ровно 100 ожидающих байтов: один producer IRQ1, один consumer desktop. IRQ1 не выделяет память, не ждёт consumer, не выводит на VGA и не читает RTC; запись/отказ занимают ограниченное число атомарных операций, без повторных попыток захвата слота. Обе ветви чтения (fast path и register/recheck) используют одну короткую IRQ-off операцию с восстановлением прежнего IF; Waker, декодирование и VGA не находятся внутри этой секции. При заполнении 101-й и последующие входящие байты отклоняются до восстановления, уведомление не теряется. Внутренний счётчик насыщается на u64::MAX, считает именно отклонённые входящие байты текущего эпизода, а не отброшенное старое содержимое, и сбрасывается при восстановлении. Consumer сбрасывает всю неопределённую ещё не обработанную очередь за O(1), публикует новое поколение сброса и разрешает новую запись. Desktop пересоздаёт PS/2 Set1-декодер до первого нового байта и после пустого poll, очищая сохранённые состояния Shift/Ctrl/Alt и неполного E0/E1-префикса. Уже выполненные команды не отменяются; потерянные байты, старое содержимое очереди, физически удерживаемые клавиши и осиротевший суффикс многобайтной PS/2-последовательности, пришедший после сброса, точно восстановить невозможно. Гарантии безграничного burst без потерь нет. Не путать это исправление с хешем исторического runtime.bin.

Clock публикует только последний snapshot и sequence. Таймер ждёт срок без polling Future на каждом тике, просроченные интервалы не восполняются серией чтений. Desktop принимает уведомление часов и обрабатывает не более 16 raw scancode в одном фактическом poll; только desktop рисует VGA. В Terminal обновляется модель времени без записи на экран, в статичных окнах меняются только восемь клеток часов; Task Manager обновляет bounded строки из копии реального registry. Система одноядерная, без вытесняющей многозадачности, потоков, процессов, дисковой записи и сети; наблюдаемая частота около одного обновления в секунду, это не обещание физической точности/энергопотребления.

### Все 27 команд OS-62

| Назначение | Команды |
|---|---|
| Базовые | `help`, `echo`, `clear`, `about`, `ticks`, `mem`, `history` |
| Система | `ver`, `uptime`, `cpu`, `sysinfo`, `date`, `time`, `ps` |
| Интерфейс | `calc`, `menu`, `color`, `neofetch` |
| Питание гостя (qemu-power) | `reboot`, `shutdown` |
| Файлы в RAM | `dir`, `touch`, `write`, `type`, `del`, `rename`, `copy` |

`help ps` показывает отдельную справку; Tab дополняет имя команды, история содержит до восьми последних непустых отправленных команд, кроме `history`. Лимиты неизменны: 72 символа команды, один плоский RAMFS 16 × 512 байт, данные не записываются ни в образ, ни на диск хоста. Редактора и файлового менеджера в этом выпуске ещё нет.

Следующие разделы сохранены для запуска и сверки **прежних выпусков OS-52 и старше**.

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

Из корня репозитория в PowerShell на уже подготовленном ПК. Нужен Python 3 в PATH. На исходниках OS-43 и новее проверяются оба профиля; для старой ветки без `qemu-power` оставьте только `$profiles = @('default')`. Каждое выполнение выделяет новый абсолютный CARGO_TARGET_DIR; старое значение окружения не используется. При коллизии создание каталога прерывает прогон, существующие сборки и `demo/` не изменяются. В одной сессии проверяйте профили по очереди: следующий bootimage заменяет только образ в новом target, поэтому снимайте размер и SHA256 сразу после каждой сборки. Параметры `-snapshot -nic none` получает каждая тестовая QEMU, а не rustdoc. Runner подменяется только для одного вызова Cargo; файлы конфигурации не меняются. Первая ошибка останавливает прогон.

~~~powershell
$ErrorActionPreference = 'Stop'
. .\env.ps1
$env:CARGO_NET_OFFLINE = 'true'
$profiles = @('default', 'qemu-power')
$repo = (Get-Location).Path
$target = Join-Path (Join-Path $repo 'target') ('checks-' + [guid]::NewGuid().ToString('N'))
if (Test-Path -LiteralPath $target) { throw 'Target already exists; choose a fresh path' }
New-Item -ItemType Directory -Path $target -ErrorAction Stop | Out-Null
$env:CARGO_TARGET_DIR = $target
Write-Output "CARGO_TARGET_DIR=$env:CARGO_TARGET_DIR"
@'
import hashlib, json, os, pathlib, subprocess, sys

runner = ['python', '-c', "import subprocess,sys;sys.exit(subprocess.call(['bootimage','runner',*sys.argv[1:],'-snapshot','-nic','none']))"]
config = 'target.x86_64-blog_os.runner=' + json.dumps(runner)
target = pathlib.Path(os.environ['CARGO_TARGET_DIR'])
if not target.is_absolute() or not target.is_dir() or any(target.iterdir()):
    raise SystemExit('Expected newly created empty absolute CARGO_TARGET_DIR')
image = target / 'x86_64-blog_os/debug/bootimage-blog_os.bin'
for profile in sys.argv[1:]:
    feature = [] if profile == 'default' else ['--features', 'qemu-power']
    for command in (
        ['cargo', 'check', '--offline', '--locked', *feature],
        ['cargo', '--config', config, 'test', '--offline', '--locked', *feature],
        ['cargo', 'bootimage', '--offline', '--locked', *feature],
    ):
        result = subprocess.run(command)
        print(profile, ' '.join(command), 'EXIT', result.returncode, flush=True)
        result.check_returncode()
    print(profile, image.stat().st_size, hashlib.sha256(image.read_bytes()).hexdigest().upper(), flush=True)
subprocess.run(['git', 'diff', '--check'], check=True)
subprocess.run(['git', 'diff', '--cached', '--check'], check=True)
'@ | python - @profiles
if ($LASTEXITCODE -ne 0) { throw 'Проверка SadulOS не прошла; см. первую ошибку выше.' }
~~~

Команды проверки не копируют бинарники в `demo/`. При отдельно согласованном выпуске разрешено только создание нового локального файла (сначала проверить выбранный путь командой `git check-ignore`) с проверкой SHA256 и размера; копирование без перезаписи (`[IO.File]::Copy(source, destination, $false)`). При занятом имени с другим SHA256 используйте свободное имя с коротким SHA, а не старый путь. Для ручного запуска образа текущей сборки в той же PowerShell-сессии используйте его абсолютный путь из CARGO_TARGET_DIR и параметры `-snapshot -nic none`, только в QEMU.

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
