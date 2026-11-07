# Проверки терминала SadulOS

## OS-35

**Исходная точка.** Проверялись исходники исправленного рабочего стола `519ca19ba3b3d9c3f888705a94d863b9da3f77f7` (`fix/desktop-audit-os27-34`). В исходной рабочей копии обнаружены только 21 подготовленный документ: навигация, два реестра и 18 карточек OS-35–52. Цели файловых ссылок проверены. Изменений ядра, конфигурации и зависимостей нет.

**Среда.** Windows x86_64-pc-windows-gnu; rustc 1.103.0-nightly (1e69bab43, 2026-12-19), LLVM 23.1.8; Cargo 1.103.0-nightly (27b02cce6, 2026-12-18); bootimage 0.10.5; QEMU 11.2.0 (v11.2.0-12142-g6a538989ad).

| Образ в demo/ | Байт | SHA256 до проверки и после неё (совпали) |
|---|---:|---|
| baseline.bin | 780800 | `98A78D6EFA97098469CF1398F757E47EDA06DE05ED773806392D68D78457546C` |
| kernel.bin | 845824 | `08F5C55A4254FF19F161603E61649C42E431B870FAD890AD4537153E025277BA` |
| desktop.bin | 875520 | `5AA5ADBFCEDD15E76CB130AF501AAA7F7619A69021D9C65491DB7D10320E1CE0` |
| desktop-fixed.bin | 876032 | `96798290B85AA02759F1DEC6177D89B60186184EA9FFF3147F2056E3C467B714` |

**Сборка и тесты.** После `. .\env.ps1` и `$env:CARGO_NET_OFFLINE='true'`: `cargo check --offline --locked`, полный `cargo test --offline --locked`, `cargo bootimage` и `git diff --check` завершились кодом 0. Сборка записала образ только в `target/x86_64-blog_os/debug/bootimage-blog_os.bin`. В гостях прошли **60/60**: библиотека 52, ядро 1, basic_boot 1, heap_allocation 4, should_panic 1, stack_overflow 1. Rustdoc: 0 примеров, код 0. Существующее предупреждение в `src/allocator.rs:72` и сообщение future-incompatibility о nightly core не изменялись.

Для изолированного прогона все тестовые ВМ использовали `-snapshot -nic none`. Эти параметры надо передавать только QEMU: при передаче через общий `cargo test -- …` все 60 гостевых тестов прошли, но rustdoc отверг параметр `-s` (код Cargo 101). В успешном повторе runner переопределён **лишь для одного вызова**, без изменения проекта. Воспроизведение из PowerShell с Python в PATH:

~~~powershell
. .\env.ps1
$env:CARGO_NET_OFFLINE='true'
@'
import json, subprocess
runner = ['python', '-c', "import subprocess,sys;sys.exit(subprocess.call(['bootimage','runner',*sys.argv[1:],'-snapshot','-nic','none']))"]
args = ['cargo','--config','target.x86_64-blog_os.runner='+json.dumps(runner),'test','--offline','--locked']
raise SystemExit(subprocess.call(args))
'@ | python -
~~~

**Прямой запуск пользовательского образа.** Из корня SadulOS:

~~~powershell
. .\env.ps1
qemu-system-x86_64 -machine pc -m 128M -drive "format=raw,file=demo/desktop-fixed.bin" -snapshot -nic none
~~~

Проверено в отдельной QEMU, без Cargo и пересборки. При автоматизации дополнительно использованы `-display none -qmp stdio -serial none -monitor none`; клавиши подавались в гостевую PS/2, вывод считан из VGA 80×25. Ожидалось три приложения и прежнее поведение консоли; наблюдения:

- При загрузке меню выбрало Terminal. Enter открыл терминал с заголовком и одним приглашением `os>`.
- `help` → `help echo clear about ticks mem history`; `echo ok` → `ok`; `history` → ровно `help`, затем `echo ok` на отдельных строках.
- `mem` → `Usable at boot: 2 regions, 126398464 bytes, 120 MiB`. Calculator принял `6*7` → `Result: 42`. System Info показал `Usable at boot: 120 MiB`, `Regions: 2` и `Ticks: 23`; Esc вернул в меню с выделенным System Info.
- Все четыре контрольные суммы после запуска неизменны. Физическая клавиатура и оконный фокус Windows не проверялись. На этом этапе замер только при 128 МиБ.

**Независимый повтор.** Все четыре команды повторно завершились кодом 0. В шести изолированных тестовых ВМ прошли те же 60 проверок. В отдельном запуске пользовательского образа подтверждены три приложения, результат 42, два региона / 120 МиБ; при обновлении System Info счётчик вырос с 33 до 41. На 197 локальных ссылках проверены файловые цели, не якоря. Проверка принята без изменения программы.

### Исходные имена тестов (60)

Имена из последовательного вывода тестовых ядер (пометка `[ok]` у каждого):

~~~text
blog_os::calculator::tests::arithmetic_is_checked_and_requires_exactly_two_decimal_operands
blog_os::calculator::tests::input_is_bounded_editable_and_reusable_after_every_answer
blog_os::desktop::tests::calculator_window_edits_clears_and_reopens_in_guest_vga
blog_os::desktop::tests::info_displays_boot_mib_and_replaces_long_fields_without_scrolling
blog_os::desktop::tests::info_samples_real_timer_only_on_entry_and_refresh
blog_os::desktop::tests::menu_cycles_and_keeps_selection_after_every_app
blog_os::desktop::tests::menu_draws_all_three_choices_in_guest_vga
blog_os::interrupts::test_breakpoint_exception
blog_os::interrupts::tick_counter_advances_once_per_increment
blog_os::shell::tests::banner_names_the_console_and_fits_one_ascii_row
blog_os::shell::tests::history_caps_nine_commands_to_the_latest_eight
blog_os::shell::tests::history_keeps_order_from_empty_to_multiple_wraps
blog_os::shell::tests::history_overwrites_a_full_length_entry_without_showing_stale_bytes
blog_os::shell::tests::history_preserves_command_text_and_skips_blank_and_history_queries
blog_os::shell::tests::line_accepts_printable_ascii_boundaries
blog_os::shell::tests::line_clear_is_idempotent_and_reuses_the_buffer
blog_os::shell::tests::line_pop_handles_empty_and_single_byte
blog_os::shell::tests::line_pop_reopens_one_slot_in_a_full_line
blog_os::shell::tests::line_rejects_nonprintable_bytes_with_free_capacity
blog_os::shell::tests::line_rejects_the_73rd_byte_without_changing_content
blog_os::shell::tests::parse_command_without_argument_trims_edge_spaces
blog_os::shell::tests::parse_empty_and_space_only_lines
blog_os::shell::tests::parse_only_uses_literal_spaces
blog_os::shell::tests::parse_preserves_inner_spaces_in_the_argument
blog_os::shell::tests::parse_returns_subslices_of_its_input
blog_os::shell::tests::shell_accepts_mem_and_keeps_the_boot_snapshot
blog_os::shell::tests::shell_accepts_ticks_and_restores_prompt
blog_os::shell::tests::shell_backspace_only_erases_accepted_characters
blog_os::shell::tests::shell_blank_input_is_silent_and_unknown_commands_do_not_block_echo
blog_os::shell::tests::shell_clear_requests_a_clean_screen_then_one_prompt
blog_os::shell::tests::shell_commands_report_only_supported_commands_and_preserve_arguments
blog_os::shell::tests::shell_enter_resets_the_line_and_prompts_once_per_enter
blog_os::shell::tests::shell_mem_rounds_mib_down_at_binary_boundaries
blog_os::shell::tests::shell_rejections_do_not_change_the_line_or_output
blog_os::stats::tests::summarize_adds_usable_ranges_and_skips_reserved_memory
blog_os::stats::tests::summarize_handles_empty_map_and_empty_regions
blog_os::stats::tests::summarize_keeps_addresses_and_lengths_above_four_gibibytes
blog_os::stats::tests::summarize_rejects_an_overflowing_total
blog_os::stats::tests::summarize_rejects_reversed_usable_ranges
blog_os::stats::tests::summarize_rejects_unrepresentable_usable_addresses_only
blog_os::task::keyboard::tests::one_key_goes_to_one_screen_and_both_escape_forms_return
blog_os::task::keyboard::tests::set1_decodes_arrows_escape_enter_backspace_and_shift_r
blog_os::vga_buffer::frame_clips_coordinates_text_and_rectangles
blog_os::vga_buffer::frame_leaves_console_position_and_color_untouched
blog_os::vga_buffer::frame_window_preserves_neighbors_and_draws_offset_shadow
blog_os::vga_buffer::test_clear_screen_clears_all_cells_and_resets_column
blog_os::vga_buffer::test_erase_last_erases_one_cell_and_reuses_column
blog_os::vga_buffer::test_erase_last_respects_column_bounds
blog_os::vga_buffer::test_println_many
blog_os::vga_buffer::test_println_output
blog_os::vga_buffer::test_println_simple
blog_os::vga_buffer::test_prompt_writes_four_cells_and_restores_writer_color
blog_os::trivial_assertion
basic_boot::test_println
heap_allocation::large_vec
heap_allocation::many_boxes
heap_allocation::many_boxes_long_lived
heap_allocation::simple_allocation
should_panic::should_fail
stack_overflow::stack_overflow
~~~

## OS-36

Исходники до изменения: `2ef449725b4d94361a8e6cfcff7a657fe51d60b3`, среда сборки, изолированный runner и параметры QEMU как в [OS-35](#os-35). На исходном образе в терминале `help mem` и `help bogus` одинаково возвращали список семи команд; `ver` → `Unknown command. Try help.` Тест `help_topic_errors_and_version_are_distinct` до изменения реализации скомпилировался и упал с кодом 35: ожидали строку `mem`, получали прежний список. Существующий тест справки теперь сверяет **весь** ответ, а не только последнюю строку; проверки echo и about сохранены.

После реализации `cargo check --offline --locked`, `cargo test --offline --locked` с изолированным runner, `cargo bootimage` и `git diff --check` → 0. Пройдено **62/62** (54 библиотечных + 8 остальных, 0 doctests); все 60 имён OS-35 сохранены. На новом `target/x86_64-blog_os/debug/bootimage-blog_os.bin` (128 МиБ, `-snapshot -nic none`, виртуальные PS/2, гостевой VGA) ожидания и результаты совпали:

| Ввод | Вывод |
|---|---|
| `help` | `help echo clear about ticks mem history`, затем `ver` отдельной строкой |
| `help mem` | `mem`, затем `Show usable memory at boot.` |
| `help bogus` / `help mem x` | `Unknown help topic. Type help.` / `Usage: help [name]` |
| `ver` / `ver x` | `SadulOS \| package 0.1.0 \| x86_64` / `Usage: ver` |
| `echo  one  two` / `about` | `one  two` / `SadulOS \| Based on Phil Opp's Writing an OS in Rust` |

Все восемь `help <имя>` показали синтаксис и описание, затем одно приглашение; максимальная длина описания 57 символов, переноса за 80 колонок не было. Проверены виртуальные клавиши, не физическая клавиатура и оконный фокус. Прежние образы не перезаписывались.

При независимом повторе подтверждены 62/62 теста, справка и версия через гостевые PS/2/VGA. Проверка принята.

## OS-37

Родитель: `b98434fa1e56b973023f75bb7d9331bce67e3766`. Среда и изолированные команды сборки: [OS-35](#os-35). На прежнем ядре `uptime` вернул `Unknown command. Try help.`; до реализации гостевой тест полного списка упал (35): вместо `ver uptime` увидел прежнее `ver`.

**Источник времени.** Профиль `-machine pc` эмулирует 8254 с входной частотой 1 193 182 Гц. В отдельной QEMU `info qtree` показала `isa-pit`. Трасса `-trace enable=pit_ioport_write` при загрузке показала управление `[0x3] <- 0x34`, затем две записи `[0x0] <- 0x0`: канал 0, режим 2, двоичная перезагрузка 0 = 65 536. Ядро не меняет настройку, IRQ0 только ведёт прежний счётчик. Оценка по доставленным IRQ: целая часть `(u128(ticks) * 65536) / 1193182`. Это не RTC и не гарантия точности при остановленной ВМ или потерянных прерываниях.

Тест на нуле, границах минуты (1092/1093 тика), часа (65543/65544), суток (1573042/1573043) и на `u64::MAX` (281443005066058:55:48) пройден. Часы не сбрасываются после 24. Полные `cargo check --offline --locked`, `cargo test --offline --locked`, `cargo bootimage` и `git diff --check` → 0. **64/64** гостевых теста (56+8), те же 62 имени OS-36, 0 doctests.

**128 МиБ, VGA/PS/2.** Команды `ticks` и `uptime` поданы в Terminal дважды с интервалом **10,000 с** между началами пар по монотонным часам хоста, без остановки QEMU: 5 → 187 тиков (**+182**), 00:00:00 → 00:00:10 (**+10 с**, ожидание 9–11). После Esc → Terminal: 198 и 00:00:11. `uptime extra` вернул `Usage: uptime`; общий список показал девять команд, `help uptime` дал синтаксис и описание. Параметры изоляции и ограничение физической клавиатуры такие же, как в OS-35.

Независимый прогон: 64/64. За 10,000 с счётчик вырос с 37 до 219, uptime с 00:00:02 до 00:00:12; после выхода и повторного входа получено 00:00:13. Проверка принята.

## OS-38

Родитель: `743b335fdcd232ade82f823cffe8b7a46e04f752`. Среда и команды проверки как в [OS-35](#os-35). Изначально `cpu` и `sysinfo` в госте возвращали `Unknown command. Try help.`; до реализации гостевой тест завершился кодом 35: `cpu x` дал эту строку вместо `Usage: cpu`. Полная регрессия после реализации: `cargo check --offline --locked`, `cargo test --offline --locked`, `cargo bootimage`, `git diff --check` → 0. **67/67** (59+8, ноль doctests), сохранены предыдущие 64 имени.

Границы CPUID проверены на синтетических регистрах: порядок EBX/EDX/ECX в vendor, все три листа марки и полные 48 байт, первый NUL, внешние пробелы, управляющие/не-ASCII байты, недоступная model и признаки, которые нельзя прочитать, все четыре комбинации SSE2/AVX. Признаки описывают CPU, не использование инструкций ОС. Ни один неподдерживаемый лист не читался.

Тот же образ `target/x86_64-blog_os/debug/bootimage-blog_os.bin` (SHA256 `060202C036D0F1E217E0000A03280C1974583683373842ED29FBF67E0279E741`, сверено до и после) отдельно запущен с `-machine pc -snapshot -nic none` при двух объёмах памяти. Команды вводились по PS/2, результаты считаны из VGA:

| ОЗУ | mem и sysinfo: области / байты / МиБ | Окно System Info: области / МиБ | uptime до / в sysinfo / после |
|---|---|---|---|
| 128 МиБ | 2 / 126337024 / 120 | 2 / 120 | 00:00:01 / 00:00:02 / 00:00:02 |
| 256 МиБ | 2 / 260554752 / 248 | 2 / 248 | 00:00:01 / 00:00:02 / 00:00:02 |

В обеих конфигурациях `cpu` и `sysinfo`: `Vendor: AuthenticAMD`, `Model: QEMU Virtual CPU version 2.5+`, `CPU features: SSE2=yes AVX=no`. Версия совпала с `ver`: SadulOS, package 0.1.0, x86_64. Самая длинная наблюдаемая строка сводки — 51 символ. В `help` ровно 11 имён, темы `cpu` и `sysinfo` открываются. `cpu x` и `sysinfo extra` вернули только синтаксис и приглашение. Проверялся виртуальный CPU, не процессор хоста; физический фокус окна не проверялся.

Независимый прогон: 67/67 и две конфигурации ОЗУ. В отдельной QEMU проверена строка model-id из 48 символов: с префиксом все 55 символов отображены на одной строке VGA. Проверка принята.

## OS-39

Родитель: `0c2db846361bc06ba24003191beb440d3d005975`. На этой базе команды `date` и `time` в Terminal были неизвестны. Тест неправильного аргумента до реализации завершился с кодом 35: `Unknown command. Try help.` вместо `Usage: date`. После реализации: `cargo check --offline --locked`, полный `cargo test --offline --locked`, `cargo bootimage`, `git diff --check` → 0. Пройдены **71/71** (63+8, ноль doctests); все 67 имён предыдущей задачи сохранены. Среда и изолированный runner: [OS-35](#os-35).

**Чтение.** Не более 16 выборок (до 9 чтений на выборку), UIP проверяется до и после полей, режим B входит в сравнение двух последовательных полных выборок. Некорректный снимок или исчерпание попыток даёт `RTC unavailable` и возврат в терминал. Подставные источники проверили BCD и binary, 12/24 ч, полдень, полночь, PM, выбросы в полях/цифрах BCD, 29 февраля, застрявший UIP, UIP в конце чтения, чередование режимов и смену года между выборками. Двузначный год означает 2000–2099; не обещается ни синхронизация по сети, ни местный часовой пояс.

**Граница аппаратного профиля.** В проверенном QEMU PC с его SeaBIOS последняя запись селектора CMOS прошивкой — `OUT 70h,00h`: бит запрета NMI уже равен 0. Ядро не меняет его, других пользователей CMOS в ядре нет. Не полагаемся на чтение порта 70h. Только запись индекса с bit7=0 и чтение порта 71h внутри краткой секции; регистр C не читается. На кандидате снята сырая трасса QEMU `-trace enable=memory_region_ops_write` с фильтром `rtc-index` / `rtc`: до команд было 28 записей, последняя 70h=00h; при успешных `date` и `time` 37 записей в 70h, ни одной с bit7=1, **0 записей в 71h**. Индексы: 00h, 02h, 04h, 07h, 08h, 09h, 0Ah, 0Bh. При замедлении трассировкой дожидались фактического ввода и вывода. Это не гарантия для иной прошивки или физического ПК.

**Проверка смены года.** Из корня SadulOS, после `. .\env.ps1` (в автоматизированном прогоне дополнительно QMP/безоконный режим):

~~~powershell
qemu-system-x86_64 -machine pc -m 128M -drive "format=raw,file=target/x86_64-blog_os/debug/bootimage-blog_os.bin" -snapshot -nic none -rtc base=2026-12-31T23:59:55
~~~

PS/2 → Terminal, вывод прочитан из VGA: до полуночи `date` → 2026-12-31, `time` → 23:59:56; затем `date` → 2027-01-01, `time` → 00:00:00. Команды с лишним аргументом показали свой синтаксис и приглашение, темы справки открылись, в списке 13 команд. Неверные часы моделировались в тестах, не записью в RTC ВМ.

Независимый прогон: 71/71. Переход на 2027-01-01 наблюдался между 23:59:55 и 00:00:01, последующий echo отработал. Проверка принята.

## OS-40

Родитель: `a968e0883d63e345b7f1f6b4fed8b40e9952ac0f`. До изменения реальная ВМ на `calc 6*7` и `menu` отвечала `Unknown command. Try help.`. Первым различающим тестом проверен пустой `calc`: до реализации гостевое ядро упало (35), вернув старую ошибку вместо `Enter an expression`. После реализации `cargo check --offline --locked`, полный `cargo test --offline --locked`, `cargo bootimage`, `git diff --check` → 0. **74/74** (66+8, ноль doctests); все 71 имя OS-39 сохранены. Среда и изолированные команды: [OS-35](#os-35).

Прямой ввод через PS/2, гостевой VGA, отдельная QEMU 128 МиБ, `-snapshot -nic none`. Получены ожидаемые результаты для десяти вызовов:

| Аргумент calc | Фактический результат |
|---|---|
| `12+30`, `3-8`, `7/2` | `Result: 42`, `Result: -5`, `Result: 3` |
| `1/0`; пусто; `2++3` | `Cannot divide by zero`; `Enter an expression`; `Expected number, operator, number` |
| `2147483647+1` | `Result exceeds i32 range` |
| `0000000000000000000001+0` (24 символа) | `Result: 1` |
| `00000000000000000000001+0` (25 символов) | `Expression exceeds 24 characters`, без отсечения |
| `6*7` после ошибок | `Result: 42` |

`menu extra` оставило Terminal и вывело `Usage: menu` с одним приглашением. `menu` показало Applications с выбранным Terminal, без `os>` поверх окна. В отдельном Calculator не было старого результата или ошибки; гостевой `6*7` дал 42. При новом входе в Terminal были только заголовок и одно приглашение. Черновик `abandoned` отменён через Esc: в истории ровно восемь отправленных строк от `calc` до `menu`, включая `menu extra`; ни черновика, ни отдельного выражения окна `6*7` там нет. Новые две темы справки открылись; в реестре 15 команд. Изменений реализации Calculator/IRQ и старых образов нет; физическая клавиатура не проверялась.

Независимый прогон: 74/74 и десять вариантов calc. Подтверждены полное совпадение VGA меню с эталонным состоянием, изоляция окна Calculator и истории Terminal. Проверка принята.

## OS-41

Родитель: `69b1d4f5d9283c3d1026619fa289c56826590b74`. Изначально в запущенной ВМ `color 0a` и `neofetch` неизвестны. Тест неправильных аргументов до разработки упал (35): для `color 00` не было ожидаемой подсказки. Затем найдена проблема первоначальной реализации: при коричневом фоне ошибки могли рисоваться тёмно-красным. Дополнительный тест реальных индексов VGA на всех 120 допустимых сочетаниях × 2 вида (prompt/error) упал на старой палитре (код 35, фон 2, обычный текст 0, ошибочный акцент 4). После исправления все 240 вариантов сохраняют фон, отличаются от обычного текста и имеют отношение яркостей минимум 4:1 с фоном стандартной палитры VGA.

Итоговые `cargo check --offline --locked`, полный `cargo test --offline --locked`, `cargo bootimage` и `git diff --check` → 0. **77/77** гостевых тестов (69+8, ноль doctests), сохранены все 74 имени OS-40. Прежняя проверка четырёх символов prompt и восстановления цвета сохранена; ожидаемый атрибут для **синего** фона теперь 1Bh, не 0Bh. Раньше приглашение всегда рисовалось на чёрном фоне. Среда: [OS-35](#os-35).

**Проверка слов VGA на итоговом образе** (реальная 128-МиБ QEMU, PS/2, `-snapshot -nic none`). В таблице коды атрибутов в hex:

| Ввод | Обычный текст/очистка | Приглашение | Ошибка |
|---|---|---|---|
| `color 0a` | 0A | 0B | 0C |
| `color 1e` | 1E | 1B | 1F |
| `color 6f` | 6F | 6E | 6E |
| `color 5f` | 5F | 5B | 5E |
| `color 6e` | 6E | 6F | 6F |
| `color 30` | 30 | 31 | 31 |
| `color` (восстановить исходную) | 0E | 0B | 0C для исходного чёрного фона |

После `clear` проверены 1996 обычных ячеек и 4 ячейки приглашения. `color 00`, `gg`, `8a` и лишний символ не изменили ранее установленный основной цвет; неверные help, calc и неизвестная команда получили цвет ошибки, следующая строка echo — основной. После Esc проверены все **2000 цветовых атрибутов** меню, Calculator и System Info относительно исходных состояний; совпали 3×2000. При возврате Terminal использовал выбранный 1E.

После очистки `neofetch` с введённой командой и новым приглашением занял **13 строк**, самая длинная — 51 символ: четырёхстрочный ASCII-рисунок монитора, версия SadulOS package 0.1.0, x86_64, AuthenticAMD / QEMU Virtual CPU version 2.5+, SSE2=yes, AVX=no, uptime 00:00:06, 2 области / 126320640 байт / 120 МиБ, VGA 80×25. Статические поля совпали с непосредственно предшествующим sysinfo. Проверялись значения VGA гостя; цветопередача физического монитора не проверялась.

Независимая проверка исправленной версии: 77/77, 6000 атрибутов окон совпали. Контраст ошибок на палитрах 5F и 6F составил соответственно 5,98:1 и 4,91:1 при стандартном VGA. Проверка принята.

## OS-42

Родитель: `2ea8be6562634993a0bcfc0b51171295406b7f3c`. На старом образе `echo ac` → ← → b → Enter возвращало `acb`, ↑ оставляла пустую строку, Tab после `n` ничего не дополнял. Новый тест отправки клавиш в маршрутизатор до реализации упал с кодом 35: в прочитанной из гостевой VGA строке был байт 99 (`c`) вместо 98 (`b`). После изменений `cargo check --offline --locked`, полный `cargo test --offline --locked`, `cargo bootimage`, `git diff --check` → 0. **80/80** (72+8, ноль doctests), сохранены прежние 77 имён. После прогона пояснено только обоснование volatile-чтения в тесте. Среда и команды: [OS-35](#os-35).

**Прямой ввод PS/2, гостевые слова VGA, 128 МиБ, отдельный образ сборки в QEMU с -snapshot -nic none:**

- `echo ac` → ← → b → Enter дало `abc`. `echo abxc` → ← → Backspace → Enter тоже дало `abc`. Символ под кареткой хранился неизменным, программное выделение одного знакоместа исчезало с отправленной строки. Физический курсор не включали.
- После девяти команд `echo h0`…`echo h8` вверх доступны h8…h1; ещё одно ↑ оставило h1. Восемь ↓ вернули введённый `draft` с позицией 3. После Esc и повторного входа черновика нет. Модульный тест также проверил отсутствие записи при редактировании отозванной строки и добавление именно по Enter.
- `ec tail` + Tab в конце первого слова → `echo tail`; хвост сохранился, Enter вывел `tail`. Для `c` показаны `clear cpu calc color`, ввод и каретка сохранены. Для `zz` и для Tab в аргументе `echo xx` сравнение всех 2000 слов гостевого экрана до/после дало совпадение. Не дополняем имя, если оно не помещается в 72 байта.
- В строке `echo ` + 67 букв (72 символа) каретка была на позиции 72. Новая буква на конце и в середине не изменила ни одного из 2000 слов; Enter вывел именно 67 букв, без переноса ввода. Проверены граничные Left/Right и Backspace на позиции 0. После очистки фон 1E сохранился; работают Shift и вставка в середине.
- После `menu` все 2000 слов меню совпали с первым снимком **до** начала редактирования; ↑ выбрала System Info, ↓ вернула исходное меню. Каретка появляется только в Terminal. После clear/возврата: 4 знакоместа приглашения, 1 программная каретка на пустом входе, остальные 1995 обычные. Это уточнение прежнего результата OS-41 (тогда каретки не было). Физический ввод и фокус окон не проверялись.

Независимый прогон на окончательных исходниках: 80/80. Подтверждены черновик, предел 72/73, Tab и маршрутизация меню. Для проверки отсутствия мигания сравнили 12 растровых кадров за 2,328 с: все кадры полностью совпали. Проверка принята.

## OS-43

Родитель: `342e3d660324e2bfdf97250e656e6e6552f06763`. На этой базе `reboot` и `shutdown` были неизвестны. Тест неправильного ввода до реализации завершился с кодом 35: `Unknown command. Try help.` вместо `Usage: reboot`. Тесты разрешённых команд перехватывают намерение, не выполняя I/O или действий питания.

**Профили.** По умолчанию механизм выключен: аппаратной ветки в ядре нет. Только явная сборка с `--features qemu-power` поддерживает **QEMU TCG pc/i440fx с ACPI PIIX4** и PMBASE 0x600. Перед фиксированными гостевыми операциями проверяются CPUID гипервизора, мост 8086:1237, устройство PM 8086:7113, база и признак включения. Это не универсальный ACPI-драйвер. Не поддерживаются физические ПК, KVM, другие гипервизоры/чипсеты. Нет команд питания хоста. Неверные аргументы не запускают аппаратный путь.

| Профиль | Проверки в изолированных ВМ | SHA256 рабочего образа сразу после bootimage |
|---|---|---|
| Обычный | 81/81 (73+8), 0 doctests | `51513EF240C0F991A44523074474755E3A52EAFEE5440742EF0527E8884195AE` |
| qemu-power | 81/81 (73+8), 0 doctests | `30CE475B552678E53A380E0007A880F61CEC7ADA3EFA0F1423BDB7479123FF9B` |

Ни одно из прежних 80 имён тестов не удалено. `cargo check --offline --locked`, полный `cargo test --offline --locked`, `cargo bootimage` и `git diff --check` → 0; для второго профиля к трём командам Cargo добавлен `--features qemu-power`. Для test применён изолированный runner из [OS-35](#os-35). Оба профиля пишут в один и тот же `target/x86_64-blog_os/debug/bootimage-blog_os.bin`, поэтому обычную сборку запускали **до** сборки второго профиля. Эти хеши относятся к наблюдаемым сборкам, не к выпуску в demo/.

**Пользовательские команды.** Интерактивные ВМ запускали с `-machine pc -m 128M -snapshot -nic none`, без `-no-reboot` и без физических дисков/проброса устройств. QMP использовали для клавиш PS/2, наблюдения RESET/SHUTDOWN и чтения VGA, **не** для инициирования этих событий.

- Обычная сборка: верные команды дали `Unavailable: rebuild with qemu-power for a QEMU PC guest.`; формы с аргументом дали свой Usage, последующий `echo alive` ответил. В `help` видны все 19 имён.
- Профиль, первая свежая ВМ: `reboot x`, `shutdown x` вернули только синтаксис, затем `echo alive` сработал. При `reboot` получены два уведомления QMP `RESET` с `guest=true, reason=guest-reset` (не две введённые команды). Появилось новое меню; вход в Terminal и `echo restarted` подтвердили повторную загрузку и рабочий ввод.
- Профиль, **другая** свежая ВМ: после той же проверки аргументов `shutdown` дал `SHUTDOWN, guest=true, reason=guest-shutdown`, процесс QEMU завершился с кодом 0. Ни остановки хоста, ни записи в сохранённые образы не происходило.

Независимая проверка повторила оба профиля: 81/81 и 81/81; обе контрольные суммы совпали. После гостевого RESET появились меню, пустая история и рабочий Terminal; в другой виртуальной машине гостевой SHUTDOWN завершил QEMU с кодом 0. Все четыре прежних образа сохранили SHA256.

## OS-44

**Состав.** Код без изменений, исходный коммит `b07249f1976798a2bb46699bfffe49cfb60fe672`. В начале в `demo/` не было `terminal.bin`; четыре прежних образа сверены с OS-35 до и после испытаний. `git check-ignore -v -- demo/terminal.bin` → `.gitignore:9:/demo/`, `git ls-files -- demo/terminal.bin` ничего не вывел. После сборки выполнено копирование с запретом замены существующего файла. Выпуск остаётся вне Git.

| Профиль | check / test / bootimage / diff --check | SHA256 немедленно после bootimage |
|---|---|---|
| Обычный | 0 / 0 / 0 / 0; 81/81, 0 doctests | `51513EF240C0F991A44523074474755E3A52EAFEE5440742EF0527E8884195AE` |
| `qemu-power` | 0 / 0 / 0 / 0; 81/81, 0 doctests | `30CE475B552678E53A380E0007A880F61CEC7ADA3EFA0F1423BDB7479123FF9B` |

Оба профиля содержат все 60 имён OS-35; сверх исходного набора добавлена 21 проверка. В каждом профиле 73 библиотечных + 8 остальных. Среда и исходный список: [OS-35](#os-35). Офлайн-команды из [реестра](README.md#порядок-приёмки), также `cargo check --offline --locked --features qemu-power`. Передавались изолирующие параметры тестового runner из протокола OS-35. Код, зависимости и конфигурация не менялись.

**Самостоятельный запуск в новом PowerShell (без Cargo):**

~~~powershell
Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS'
. .\env.ps1
Get-FileHash -LiteralPath .\demo\terminal.bin -Algorithm SHA256
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=demo/terminal.bin" -snapshot -nic none
~~~

Поменять `128M` на `256M` для второго запуска. Сохранённый `demo/terminal.bin`: **983552 байта**, профиль `qemu-power`, SHA256 как во второй строке таблицы до и после испытаний. Все четыре интерактивных запуска читали этот файл, не `target/`; гостевые клавиши доставлялись через эмулированную PS/2, изображение проверялось по 2000 словам VGA. Графический фокус физической клавиатуры не проверялся.

| Та же сохранённая копия | Снимок `mem` / `sysinfo` | Окно System Info | RTC: отдельные date и time | Возвраты в Terminal |
|---|---|---|---|---|
| 128 МиБ | 2 региона, 126291968 байт, 120 МиБ | 2 / 120 МиБ | 2026-12-23, 01:03:47 | 20/20 |
| 256 МиБ | 2 региона, 260509696 байт, 248 МиБ | 2 / 248 МиБ | 2026-12-23, 01:03:55 | 20/20 |

В каждой ВМ реально введены 17 команд: `help echo clear about ticks mem history ver uptime cpu sysinfo date time calc menu color neofetch`. Полный ответ help совпал с 19 именами реестра. Две оставшиеся команды фактически выполнены последними в отдельных ВМ:

1. В Terminal проверить `echo one  two`, `about`, `ticks`, `mem`, `ver`, `cpu`, `uptime`, `sysinfo`, `date`, `time`, `neofetch`: сохранены внутренние пробелы, версия 0.1.0/x86_64, AuthenticAMD, QEMU Virtual CPU version 2.5+, SSE2 yes/AVX no, данные не противоречат друг другу. `neofetch` вывел 11 непустых строк данных вместе с информацией VGA 80×25. `calc 6*7` → 42; `calc 1/0`, `help bogus`, `menu extra` вернули точные сообщения об ошибках и рабочее приглашение.
2. Установить `color 0a`, очищать экран после каждого из 20 возвратов (10 Esc и 10 `menu`): меню идентично по 2000 словам, выбранная палитра сохраняется, `color` восстанавливает исходную. Выполнить `echo h0` … `echo h8`, затем `history`: ровно h1…h8. Проверены возврат черновика с позицией, отмена Esc, Tab для `ec`, вставка в середине `echo ac` → abc. При 72 введённых символах 73-й не менял ни одной ячейки VGA. В Calculator `6*7` → 42, окно System Info совпало с `mem`.
3. В отдельных новых 128-МиБ ВМ проверить `reboot x`, `shutdown x` (только Usage, следующий echo работает). В одной ВМ единственная введённая `reboot` вызвала два уведомления QMP RESET с `guest=true, reason=guest-reset`; снова появились меню и работоспособный Terminal (`echo restarted`). В другой `shutdown` → QMP SHUTDOWN, `guest=true, reason=guest-shutdown`, процесс гостевой ВМ завершился с кодом 0. Для этих запусков не использовались `-no-reboot` или команды питания монитора/хоста.

Только профиль PC/TCG i440fx/PIIX4 с ACPI. Нет RAMFS, физического накопителя, сети или гарантии для произвольных платформ. Неизменные SHA четырёх предыдущих образов указаны в [OS-35](#os-35).

Независимый прогон повторил 81/81 на обоих профилях, 19 команд, 20 кругов навигации (60 возвратов), две конфигурации памяти и гостевые RESET/SHUTDOWN. Якорь `#os-44` сверен после исправления заголовка; SHA образа не изменился.
