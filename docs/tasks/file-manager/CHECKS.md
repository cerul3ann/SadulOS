# SadulOS · Проверки этапа 7

## OS-70

### Исходное состояние до изменений

- Принятый OS-69: `bc2cdb59e19719e9e96752a938cda6ed951d9361`, исходники выпуска Editor: `89573752e5002a80024d8a12a180b80ec28fca05`; [протокол OS-69](../editor/CHECKS.md#os-69).
- Локальная ветка `feature/os-70-file-list` от принятого OS-69; `main` не изменён.
- До изменения исходников реально запущен именно `demo/editor.bin` (1035776 байт), по одному гостю на 128 и 256 МиБ с `-snapshot -nic none`. Оба сценария/оба QEMU завершились кодом 0: edit demo.txt → Hello SadulOS! → F2/Esc, повторное открытие и отказ от изменения, type/dir (1 файл/14 байт), ps с двумя настоящими desktop/clock и ростом POLLS clock после пяти секунд без клавиш, Task Manager, Calculator, System Info, 28 команд/4 пункта, часы/цвет/ввод. Логи `../runtime-checks/os-70-rust-baseline-a1/gui-{128,256}-a1.log`, raw VGA и скрипт наблюдения рядом (лог сохраняет название исходного сценария OS69).
- Восемь существующих образов перед изменением:

| Файл | Байты | SHA256 |
|---|---:|---|
| baseline.bin | 780800 | `98A78D6EFA97098469CF1398F757E47EDA06DE05ED773806392D68D78457546C` |
| desktop-fixed.bin | 876032 | `96798290B85AA02759F1DEC6177D89B60186184EA9FFF3147F2056E3C467B714` |
| desktop.bin | 875520 | `5AA5ADBFCEDD15E76CB130AF501AAA7F7619A69021D9C65491DB7D10320E1CE0` |
| kernel.bin | 845824 | `08F5C55A4254FF19F161603E61649C42E431B870FAD890AD4537153E025277BA` |
| ramfs.bin | 1032704 | `39B9C6B03666D35ADBAF96C3351EC9E1322C5D84508E94580F6FCE0ED5C7714F` |
| terminal.bin | 983552 | `30CE475B552678E53A380E0007A880F61CEC7ADA3EFA0F1423BDB7479123FF9B` |
| runtime.bin | 1046016 | `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7` |
| editor.bin | 1035776 | `8321F52D6D570478ACE0AE12E7EBB8378E7637FEEDCAEFEB9AD1BDE08FA916FC` |

### RED и реализация

- Перед реализацией добавлены три новых гостевых теста в `src/shell.rs`. `cargo test --offline --locked --lib` с безопасным QEMU runner в новых `target/os-70-rust-red-a1`, default и qemu-power: оба exit 101, E0599 — отсутствует `Shell::file_list`; тестовый гость ещё не собирался. Фактические логи `../runtime-checks/os-70-rust-red-a1/{default,qemu-power}-test.log` и results.json.
- `src/file_manager.rs`: `FileList::from_ramfs` синхронно читает `RamFs::entries` в порядке dir и копирует только проверенные имена `Name` с исходным написанием (до 24 байт) и длины `u16`. Фиксированный массив из 16 `Option<Entry>`, число записей, сумма длин и выбранный индекс; None на пустом списке, Some(0) при новом входе. `get` проверяет границы, `iter` ограничен текущими записями. `Shell::file_list` читает ту же `self.files`, ни второй RAMFS, ни содержимого файлов, ни заимствований через await, ни дополнительной аллокации в модели. Реальный `size_of_val(&full)` в обоих гостевых сборках — 512 байт, не 8192 байта текстов. `src/lib.rs` — объявление модуля; интерфейс и клавиши пока не подключены.
- `file_list_empty_single_exact_name_length_selection_and_owned_snapshot`: пустой каталог, None, нулевая сумма, get(0)/get(usize::MAX) отсутствуют; 24-байтовое смешанное имя с размером 0, точный dir, выбран первый индекс; после удаления новый снимок снова пуст; прежний снимок сохраняет имя/размер и после уничтожения Shell.
- `file_list_full_sixteen_exact_order_bytes_and_seventeenth_rejected`: 16 файлов через команды Shell и Editor save, каждый заполнен 512 байтами; несортированный исходный порядок и точное написание каждой записи, 16/8192, get(16) отсутствует, seventeenth touch возвращает Directory full, снимок и итог прежние.
- `file_list_refresh_reuses_actual_shell_catalogue_after_commands_and_editor`: команды touch/write/copy/rename/del, изменение Editor до/после save; новое имя Beta 1 байт, Copy 6 байт, total7, точно совпадают с dir/type. Старый снимок Zed.TXT 3/Alpha 0 остаётся независимым.

### GREEN и регрессия Rust

Свежий `target/os-70-rust-a1`; выполнены `cargo check --offline --locked`, `cargo test --offline --locked` с QEMU runner (`-snapshot -nic none`), `cargo bootimage` по README, затем те же три проверки с `--features qemu-power`. Все 158 прежних имён сохранены дословно, добавлены 3 реальных новых случая. Модель до подключения UI не используется production-экраном (ожидаемые предупреждения unused/dead_code); зависимость/конфигурация не изменены.

| Профиль | check/test/bootimage exit | [ok] | Байты | SHA256 |
|---|---|---:|---:|---|
| default | 0/0/0 | 161 | 1032704 | `C2380F712B40B0022609834AF009B1F11F2F7294734A8BFA5956C53E424F9EA2` |
| qemu-power | 0/0/0 | 161 | 1035776 | `2BD7B60E628928429070B7B19DE59CF6D438DD295FD7EE7B03F1268B97561267` |

Фактические результаты `../runtime-checks/os-70-rust-a1/results.json`, шесть cargo логов; `git diff --check` exit0. Проверка свежего qemu-power образа, не прежнего demo, по одному отдельному гостю 128/256 МиБ: скрипт `observe70.py`, `gui-{128,256}-a1.log`, 26 raw VGA × 4000 байт. Оба observer и QEMU exit0 с первой попытки:

- 4 прежних приложения и циклическая навигация, File Manager ещё не представлен; полный help 28 команд/Tab. Часы меню за 5.062 с без клавиш: sequence1→6/1→5, изменились лишь позиции 60,62,63 строки 0, настоящие desktop/clock POLLS росли.
- Реальные клавиши Editor: edit demo.txt, Hello SadulOS!, F2, Esc, type/dir1/14, смешанное написание при открытии, черновик/подтверждение N/Esc/Y; сохранены часы (точные сравнения 2000 слов в Editor/подтверждении), цвет/курсор/история.
- ps дважды: реальные ID0/1, tokens 0x80/0x101, clock polls21→25 за 5.062 с (128), 20→25 за 5.078 с (256); все VGA слова Terminal за паузу равны. Manager idle: 495/27→498/29 и 496/27→499/29, изменены лишь 63,716,796; R и Esc, Calculator 42, Info Ticks 611→611→627 / 613→613→627 (только R), mem120/248 MiB. Повторный ввод, цвет, редактируемая команда и сохранённый RAMFS прежние.
- QMP чтение actual ELF registry и входного кольца: те же две задачи, финальные POLLS desktop628/629 и clock37/37, Waiting; кольцо (0,0,0,0) → (20,20,0,0), без drop/reset в этом сценарии. QMP quit только после наблюдения. Нет заявлений о работе будущего окна File Manager или операций с ним; этот этап проверяет только каталог в реальных гостевых тестах.
- Повторная сверка SHA256 всех восьми `demo/*.bin` после прогона совпадает с исходной таблицей, никакого копирования/перезаписи и никакого нового выпуска.

### Независимая приёмка

- Lead — ОДОБРЕНО: проверены фактические три исходных файла и тесты, строго ограниченная модель каталога, единая RAMFS, порядок, выбор и владение данными. Замечаний, препятствующих приёмке, нет.
- Review — PASS: independent baseline `demo/editor.bin` 9/9+9/9 (128/256 МиБ), фактические edit baseline70.txt → keep70/F2/Esc/type/dir1/6, повторное открытие, ps две задачи, ни drop/reset; оба гостя/observer exit0. Логи `../runtime-checks/OS-70-Review-baseline-a1`, 6 raw frames.
- Независимая свежая сборка default/qemu-power: 161+161, точные 158 прежних +3 новых, все шесть exit0, байты и SHA каждого профиля совпали с таблицей Rust, измерено 512 байт метаданных. Реальные свежие 128/256 МиБ 36/36+36/36, обе первые попытки observer/QEMU exit0, 44 raw frames, включая actual Shell touch/write/copy/rename/del, точное dir и новый каталог в гостевых тестах; Editor/clock/ps/TM/Calc/Info/Terminal/RAMFS, 28 команд/4 пункта/2 задачи, без нового окна/команд. Логи `../runtime-checks/OS-70-Review-a1`. Все восемь SHA прежних образов идентичны; протокол сверён.

## OS-71

- Исходная принятая точка OS-70 `53786d12bfb3b9cb334660593422caa17268cfbd`; отдельная ветка `feature/os-71-file-manager`, восемь существующих образов из [OS-70](#os-70) сохранены.
- RED до production-изменений: два новых гостевых теста в desktop.rs/task/keyboard.rs. Fresh `target/os-71-rust-red-a1`, cargo test --offline --locked --lib, default и qemu-power: оба exit101, E0432 (SelectionKey отсутствует), E0599 (Screen::FileManager и методы Desktop отсутствуют), гостевой тестовый образ ещё не построен. Внешние `../runtime-checks/os-71-rust-red-a1/{default,qemu-power}-test.log` и results.json.
- File Manager — пятый пункт APPS после Task Manager, строка 15 меню, прежние четыре строки/геометрия и палитра сохранены. Из Terminal Esc → Up → Enter создаёт актуальный снимок через один Shell в том же порядке dir, первый выбор/None; Esc освобождает активный снимок и возвращает к пятому пункту. Маршрут не передаёт открывающий Enter вторично. Up/Down не циклят, Home/End выбирают края; пустой список и неподдержанные Enter/F2/F5/F6/F8 не меняют экран/каталог.
- Взаимоисключающие состояния ActiveWindow::None/Editor/Files используют одну область хранения в Desktop: не держим неактивный снимок рядом с черновиком редактора, без новой аллокации. Прежняя проверка размеров OS-68 не ослаблена, фактическое измерение **точно прежнее** в обоих гостях: EditorBuffer1048, EditorSession1080, Desktop1192, Shell888, desktop Future2200, clock Future56, heap102400 байт; FileList512. Это размеры типов, не суммарный high-water кучи/стека.
- `src/file_manager/view.rs`: общий Frame, окно x9–70/rows1–22, shadow row23, footer24. Заголовки Name/Bytes row2, строки3–18 для всех16, точное написание (24 байта) и длина (0..512), выделение единственным знаком > (x11) и cyan0x30 x11–68; прочие поля face0x70. Итог row19 Files n/16, Bytes n/8192, строки20–21 пока чистые. Полная перерисовка при смене выбора убирает старые хвосты; при clock notification только row0 cols56–63. После Esc старое окно не рисуется. Пустая строка No files, footer только Up/Down, Home/End, Esc: карточка требует добавлять подсказки по фактически реализованным действиям; F2 New и прочие операции будут в следующих карточках, не имитируются.
- `file_manager_window_draws_full_sixteen_and_clears_after_shrink_and_clock`: настоящий RAMFS (16×512=8192, max24 original case), полный ожидаемый экран сравнивается по 2000 u16 (символы и атрибуты), выбор первого/второго/последнего, границы, Home, clock-only patch с сохранением выбора, после Esc stale render не меняет меню, повторный вход с одним нулевым файлом, затем пустой и все четыре навигационные клавиши no-op.
- `set1_file_manager_entry_navigation_inert_operations_and_fresh_shell_catalogue`: реальные make/break Set1 через существующий декодер/route: Terminal touch/write двух файлов, Esc/Up/Enter, вывод размеров/суммы, Up/Down/Home/End, неподдержанные клавиши включая Enter/F2/F5/F6/F8 без эффекта на все 2000 слов, точный каталог, Esc → Menu fifth selection, возврат Terminal, удаление/изменение длины/новый файл, свежий вход и выбор первой записи.
- Все 161 прежних имён сохранены; адаптированы только ожидаемые переходы нового меню: исторические тесты меню проверяют теперь все5 и 2000 ячеек (row15 дополнительно), TM из Terminal Up×2, Info Up×3, прежние Timer/R/Esc/20 входов/registry/clock assertions не убраны.

GREEN, свежий `target/os-71-rust-a1`, README check/test/bootimage default, затем qemu-power с `--features qemu-power`; все гостевые QEMU с `-snapshot -nic none`.

| Профиль | check/test/bootimage exit | [ok] | Байты | SHA256 |
|---|---|---:|---:|---|
| default | 0/0/0 | 163 | 1047040 | `939F235C66F729AF3C2E145C8FFE422F9D213CF0D44BFAA8F7A86404217F0179` |
| qemu-power | 0/0/0 | 163 | 1050624 | `14781FCC9F8D1AD65A102FA93F0D574A84EAF341FDAA20DC74EF07D1F627F3CB` |

Фактические шесть cargo логов и results.json в `../runtime-checks/os-71-rust-a1`; все 161+2 имени совпадают в обоих профилях, `git diff --check` exit0.

### Фактический PS/2/VGA Rust

Свежий qemu-power из таблицы, две независимые ВМ pc/TCG 128/256 МиБ с `-snapshot -nic none`, обе первые попытки observer/QEMU exit0. `../runtime-checks/os-71-rust-a1/observe71.py`, gui-{128,256}-a1.log, 48 raw VGA × 4000 байт (33 полных сравнения именно File Manager на каждой ВМ, дополнительно сохранены кадры часов/Editor/Manager/меню).

- Все пять пунктов после boot в порядке Terminal/Calculator/System Info/Task Manager/File Manager, циклические переходы в обе стороны; help28. Реальный Terminal Esc→Up→Enter, пустая таблица None, 0/0, No files, только активные подсказки; ↑/↓/Home/End, Enter/F2/F5/F6/F8 и x инертны. Clock idle не изменяет окно: 2.172/2.188 с seq8→10, diff ровно [63], фактические обе задачи +2 polls.
- Через Terminal touch/write созданы 15 записей в несортированном порядке с размерами 0–14; 16-я с исходным именем ABCDEFGHIJKLMNOPQRSTUVwx (24 байта) заполнена в существующем Editor реальными 512 клавишами (10 ms hold/25 ms delay, проверка полного экрана после каждого блока64), сохранена F2 и закрыта Esc. dir содержит все16 в том же порядке и 617 байт; список совпадает по всем2000 словам и атрибутам, 16-я строка видна без прокрутки. Гостевой unit-тест отдельно подтверждает 8192 байт на всех16 полных файлах.
- Проверены крайние позиции первой/последней, движение/остановка, Home/End и единственное выделение; повторные неподдержанные клавиши не меняют никакого слова вне часов, каталог через dir неизменен. В полном окне сохранился выбранный индекс15 за 2.172 с без клавиш, clock seq50→52, точный diff [63], desktop2155→2157/2151→2153 и clock50→52. Esc выбирает пятый пункт, следующая смена секунды только [63] в меню, старое окно не восстанавливается.
- Через тот же Terminal del Zed.TXT/copy alpha tail/rename Note-3 Renamed/write alpha updated: dir16/624, свежий вход выбирает первый alpha 7 байт, Renamed 2, новый tail 1 в конце. После удаления лишних — 2/9 с чистыми хвостами, затем 0/0 и None. Сопоставлены точные имя/длина/порядок/итог с dir на каждом шаге; ничего за пределами карточки не подключено.
- Регрессия прежней системы: edit demo.txt → Hello SadulOS! → F2/Esc/type/dir1/14, смешанный регистр/черновик/Y/N/Esc, clock-only Editor и подтверждение, палитра и история; три строки с повторами, ps дважды за 5.063 с без клавиш, clock polls81→86, Terminal all2000 неизменны. Manager idle actual 3212/88→3215/90 и 3208/88→3211/90, изменения только окна и header; R/Esc. Calculator42, Info Ticks1754→1754→1770/1769 при R, mem120/248 MiB. QMP registry: те же desktop ID0/token0x80 и clock ID1/token0x101, финальные POLLS3348/3344 и97/97 Waiting; FIX ring (0,0,0,0)→(43,43,0,0) обоих гостей. QMP quit только после наблюдения.
- Все восемь `demo/*.bin` после проверок совпадают с таблицей OS-70 и исходными размерами/SHA, не перезаписывались. Новый release на этом этапе не создавался.

### Независимая приёмка

- Lead — ОДОБРЕНО: четыре исходных файла строго в зоне задачи, общий ActiveWindow сохраняет реальный размер Desktop1192/Future2200 и прежние проверки без ослабления, FileList512. Проверены управление экранами, границы Frame и навигации, исключение stale redraw, неподключённые операции инертны; замечаний нет.
- Review — PASS: independent fresh 163+163 exact 161+2, все шесть exit0, байты и SHA обоих профилей совпадают, измеренные размеры прежние. Реальные 128/256 МиБ **79/79+79/79** (оба первые прогоны observer/QEMU exit0; 122 raw VGA): из Terminal Esc/Up/Enter, пусто и инертные будущие клавиши, полный actual 16×512=8192 (один 512-байтовый файл создан Editor, 15 через реальные Shell copy), max24 mixed-case, все 16 строк и каждый индекс/цвет/маркер, крайние позиции. Idle patch только idx63, Esc возвращается к пятому пункту без stale redraw; реальные Shell изменения/повторный вход mixed15/6151, затем один и пусто очищают лишние строки. Прежние Editor и Runtime, menu5/help28/two IDs/FIX retained. Логи `../runtime-checks/OS-71-Review-a1`; 8 SHA совпали, протокол проверен, предыдущий OS-70 сохранён без изменений.

## OS-72

- Принятый родитель OS-71 `d417e6985787ff298e56015977fd3943c4bc2818`, новая локальная ветка `feature/os-72-file-editor`. До работы восемь существующих образов совпадали с [OS-70](#os-70).
- **RED фактический гостевой тест**, до изменения production: в `src/task/keyboard.rs` добавлены два теста реального Set1 decoder/route. Fresh `target/os-72-rust-red-a1`, cargo test --offline --locked --lib, default и qemu-power с безопасным QEMU runner: оба exit35, тест `set1_file_manager_existing_editor_preserves_origin_save_discard_and_history` дошёл до Enter на существующем выбранном файле и завершился [failed], фактический Screen FileManager вместо ожидаемого Editor (keyboard.rs:504). Не искусственная ошибка компиляции; логи `../runtime-checks/os-72-rust-red-a1/{default,qemu-power}-test.log` и results.json.
- В FileList добавлены копия выбранного проверенного Name и восстановление выбора по Name (тот же case-insensitive Name, исходное написание берётся из фактической RAMFS). При отсутствии имени — первая запись или None. Enter в пустом списке остаётся no-op; когда выбран существующий файл, `Desktop::file_manager_open_selected` вызывает `Shell::open_existing_editor` на той же files; `EditorSession::open_existing` использует существующий editor_source и общий загрузчик OS-65, не создаёт NEW для отсутствующего файла. При неверном устаревшем выборе остаётся каталог с актуальным снимком/error row20. Нет фиктивных команд, второй RAMFS, записи в историю или нового редактора.
- ActiveWindow всё так же взаимоисключающий, ActiveEditor имеет малый EditorOrigin::{Terminal,FileManager}, имя уже хранится в EditorSession. При clean Esc/Y закрытии в File Manager берётся копия Name, освобождается черновик, собирается свежий список после действительного save/discard и выбирается то же имя, если оно есть, иначе первый/None. Терминальный путь оставляет один обычный prompt/palette (единственная история команды edit), FM не печатает prompt и не пишет историю. N/n или Esc в confirm восстанавливают Editor и прежний черновик/ошибку; Y/y закрывает только текущий документ, F2 остаётся в Editor с тем же save OS-65. Общий route Editor до Escape, нет повторной отправки Enter/Esc. Для списка добавлена только подсказка Enter Open, F2/F5/F6/F8 остаются неподключёнными до своих карточек.
- `set1_file_manager_existing_editor_preserves_origin_save_discard_and_history`: пустой каталог Enter без изменений; существующий нулевой файл на второй строке открывается SAVED, ввод hello/F2 сохраняет5, Esc возвращает именно вторую строку; повторный вход +x, N/Esc отменяют подтверждение без изменения текста, Y отбрасывает только unsaved x. Существующий полный512 с исходным написанием Note.TXT открывается с полным счётчиком, 8×Down к EOF, 513-й байт даёт Full, Backspace/вставка q и F2 сохраняют точные 511 исходных байт + q; Esc к выбранному полному файлу, один следующий Esc к пятому пункту, Terminal один prompt и 0a, история точных четырёх предыдущих команд без фиктивного edit и введённого текста, type alpha=hello, обычный Terminal edit alpha Esc возвращается в Terminal.
- `set1_file_manager_stale_selection_refuses_missing_and_reselects_name_after_order_changes`: тестовое синхронное изменение того же Shell между событиями (производственный desktop единственный владелец, нет конкурентного изменения). middle после удаления first возвращается к новому индексу0; удалённый middle в старом снимке Enter не открывает NEW и не воссоздаёт файл, Not found и актуальное имя last; если удалён последний открытый файл, clean Esc возвращает пустой список и None. Старая проверка OS-71 сохранена, только Enter уже не инертен: проверяет существующий Editor и точный возврат без изменения каталога; full VGA oracle дополнен реализованной подсказкой.

GREEN, свежий `target/os-72-rust-a1`, README check/test/bootimage default, затем qemu-power с `--features qemu-power`; все гостевые QEMU с `-snapshot -nic none`.

| Профиль | check/test/bootimage exit | [ok] | Байты | SHA256 |
|---|---|---:|---:|---|
| default | 0/0/0 | 165 | 1057280 | `A09018B8209DC8D48E22F6993F26C764F2FB2EFCA90F964982EBDE4F36687C15` |
| qemu-power | 0/0/0 | 165 | 1060352 | `2A8CB2987CAF479FAD3E421B50B3B245CB7CDF73759A8372F574464CDD4F334D` |

Шесть cargo логов и results.json: `../runtime-checks/os-72-rust-a1`, точные 163 прежних +2 новых имён в обоих профилях. Старые memory assertions неизменны, фактическое измерение OS68 точно прежнее Buffer1048, Session1080, Desktop1192, Shell888, desktop Future2200, clock Future56, heap102400 байт; FileList512. Никакой дополнительной постоянной FS/очереди/Future или копии каталога при открытом Editor. `git diff --check` exit0.

### Фактический PS/2/VGA Rust

Свежий qemu-power из таблицы, настоящие отдельные QEMU pc/TCG 128/256 МиБ с `-snapshot -nic none`, обе первые попытки observer/QEMU exit0. `../runtime-checks/os-72-rust-a1/observe72.py`, gui-{128,256}-a1.log, 68 raw VGA×4000 байт; 25 точных полных сравнений File Manager и 40 Editor на каждой ВМ, плюс idle patches/обычные приложения.

- Пятое меню с циклической навигацией, Terminal Esc/Up/Enter, пусто Enter и nav/F2/F5/F6/F8 inert, нет нового файла, No files, footer Enter Open. Через Terminal созданы Zed.TXT=abc (3), alpha 0, ABCDEFGHIJKLMNOPQRSTUVwx (24 байта) с фактическим 512-байтовым разносимвольным текстом в Editor (10ms hold/25ms delay, точная проверка блоков64, F2/Esc). dir3/515.
- В File Manager выбран не первый alpha, Enter открывает существующий SAVED 0/512, ввод hello, F2 сохраняет и остаётся в Editor. Esc возвращает выбранный индекс1, длина5/итог520. Повторный Enter загружает hello, x не сохранён; Esc показывает Y/N, F2/Enter/left/x в confirm не меняют данные, N и Escape восстанавливают тот же черновик/курсор, Y закрывает только Editor и возвращает к alpha. Clock patches all2000: Editor 2.156/2.172 с seq28→30 diff[63], modal2.171/2.156 с seq30→32 diff[62,63], list2.156/2.171 с seq33→35 diff[63]. Selection/имя/текст/ошибка/рамка остались точными, обе настоящие задачи +2 polls при каждом idle.
- End выбирает существующий max24 полный файл, Enter точные512, 8×Down к EOF, 513-й q rejected с Full без изменения текста, Backspace и новая q +F2 сохраняют заменённый последний байт. Esc к тому же выбранному индексу2 и 512, повторное открытие и clean close точные; после FM Esc→пятый пункт→Terminal один prompt и 0a. Реальный dir3/520, type alpha=hello (не hellox), type полного файла: точные512 байт, все7 строк 80-cell VGA с проверкой остатка, Zed.TXT=abc. Отдельная история до/после FM совпала дословно из восьми отправленных ранее Terminal команд: dir, dir, color 0a, touch Zed.TXT, write zed.txt abc, touch alpha, edit ABCDEFGHIJKLMNOPQRSTUVwx, dir; ни фиктивного edit, ни содержимого черновика. Обычный Terminal edit ALPHA закрывается в Terminal с одним prompt/palette и одной историей. После удаления трёх файлов пустой список и Enter safe.
- Regression прежних приложений: реальный edit demo.txt → Hello SadulOS! → F2/Esc/type/dir1/14, смешанный регистр/dirty confirm, help28/Tab, menu5, повторы/цвет/курсор и сохранённый RAMFS. ps дважды за 5.047/5.094 с, actual clock58→62/63, Terminal все2000 u16 одинаковы. TM idle 2347/64→2350/66 и2351/67, changes [63,715,716,796], R/Esc. Calculator42, Info Ticks1315→1315→1331 / 1316→1316→1332 только R, mem120/248 MiB. QMP ELF actual ID0/token0x80 desktop и ID1/token0x101 clock, те же две задачи, final polls2484/74 Waiting обе; FIX ring (0,0,0,0)→(78,78,0,0). QMP quit лишь cleanup после наблюдения.
- Все восемь `demo/*.bin` после испытаний совпадают с таблицей OS-70 и исходными размерами/SHA. Старые выпуски не перезаписывались, новый не создавался.

### Независимая приёмка

- Lead — ОДОБРЕНО: проверены шесть исходных путей, общий существующий Editor и фактическая RAMFS, строгий existing loader, owned Name и origin, безопасный stale/fallback, выбор по имени, один уровень Esc и отсутствие лишнего ввода/истории. Проверены память и границы, Desktop1192/Future2200 прежние; замечаний нет.
- Review — PASS: independent fresh 165+165 exact 163+2, все шесть exit0, байты и SHA обоих профилей совпали, измеренные размеры прежние. RED35/35 реальный guest. Фактические 128/256 МиБ **84/84+84/84**, первые попытки observer/QEMU exit0 и 128 raw VGA: из непервой строки существующий пустой SAVED, сохранено11 с возвратом к тому же выбранному файлу и свежим итогом517→528; N/Esc, Y discards only unsaved, exact clock normal/modal/list; max24 full512/513 Full/delete replace/F2/reopen/511 save exact, dir/type и точная сохранённая history без записей из FM, Terminal edit отдельно один prompt/palette/history once, help28/menu5/two IDs/FIX, прежние приложения. Логи `../runtime-checks/OS-72-Review-a1`, восемь SHA совпали; протокол и неизменный предыдущий OS-71 сверены.
