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
