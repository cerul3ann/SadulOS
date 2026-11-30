# SadulOS · проверки этапа 6 (Editor)

## OS-63

Историческая точка выпуска этапа 5 — принятый OS-62 `3423fc79192f021c97d8378d4fa3e165a4b3888b`; локальный исторический `demo/runtime.bin` (1046016 B, SHA256 `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7`, source `6df4548575b73d76beadcd46bfa292bd330fb3be`) сохранён и не содержит последующего FIX-IRQ1. После отдельного принятого исправления [FIX-IRQ1](../runtime/CHECKS.md#fix-irq1) фактическая база OS-63 — `c65998a78a8313d1ca2d6fb77330f5d54e867d12`, ветка `feature/os-63-editor-buffer`. Accepted FIX 129+129 [ok], default1011712 B SHA `AAD4DF7F6AC72EAE125D88B87317E1CE8382831D2B7E43A1ED35DCBB2CC2CD85`, temporary qemu-power1014784 B SHA `091D9DA938451CA85BB179EA04890ED0BBB49DF8E671465231CE5EEA19703958` (не новый demo). Входная сверка Git/чистого дерева и seven SHA совпала. Изменены только src/editor.rs, объявление модуля src/lib.rs и разрешённые документы текущей карточки.

### RED до реализации

Пять actual guest test_cases написаны в новом src/editor.rs до появления EditorBuffer/BufferError, добавлено объявление модуля. Fresh `target/os-63-rust-red-a1`, оба cargo test --lib --offline --locked с предусмотренным изолированным runner: **exit101/101**, ожидаемая compile error E0432 unresolved imports super::BufferError, super::EditorBuffer; guest ещё не запускался. Логи `../runtime-checks/os-63-rust-red-a1/{default,qemu-power}-red-test.log`, results.json. Реализация после RED, без искусственной подмены результатов.

### Буфер и GREEN

EditorBuffer владеет только двумя [u8;512] (original/draft) и тремя usize (original_len,len,cursor): реальный guest size_of == 1048 B на x86_64, no heap/unsafe/new dependencies. Load &[u8] проверяет размер (513 Full) и каждый ASCII 0x20..0x7e до копирования; owned source не alias draft, cursor начинается 0. Read-only bytes(), original(), len/is_empty/cursor; set_cursor принимает 0..=len, иначе InvalidPosition без изменения. Insert сначала printable validation (InvalidText), затем capacity (Full), copy_within right/len+1/cursor+1; Backspace0/Delete at len false no-op, delete shifts used suffix left and clears freed byte; original остаётся неизменным. Dirty сравнивает использованные slices (включая length, exact spaces), обратное редактирование делает false независимо от cursor. Нет экранных строк, сеансов, сохранения, RAMFS или клавиш Editor на этом этапе.

Пять новых actual [ok]:
- editor_loads_empty_single_511_and_512_exact_and_refuses_513: exact 0/1/511/512 accepted, printable edge/space, initial cursor0, original/draft, 513 Full.
- editor_rejects_every_nonprintable_byte_and_invalid_position_without_mutation: все 0..31,127..255, при load и insert InvalidText; cursor/length/draft/original/dirty unchanged, out-of-range len+1 и usize::MAX отвергнуты.
- editor_inserts_start_middle_end_and_reverse_edit_restores_exact_spaces: insertion в трёх позициях, Backspace/Delete и cursor, exact spaces, reverse dirty false.
- editor_full_rejection_preserves_state_and_deletion_reuses_one_slot: 511→512, 513-й printable Full в начале/середине/конце без изменения, Delete освобождает место, последующая вставка, full original512 inverse restores dirty false.
- editor_owns_two_bounded_buffers_and_empty_and_edge_removals_are_noops: actual 1048 B size, копия источника независима после изменения source, original/draft address distinct, empty/edge noops, cursor-only no dirty, erase/restore exact, empty→space→empty dirty false.

Fresh `target/os-63-rust-a1`, полный [README block](../../../README.md#проверка-в-изолированных-вм) в обоих профилях, SHA сразу после bootimage до следующей сборки; все129 предыдущих уникальных имён (включая FIX-IRQ1) сохранены и добавлены ровно5, sets обоих профилей равны.

| Профиль | check/test/bootimage | [ok] | Размер, B | SHA256 |
|---|---|---:|---:|---|
| default | 0/0/0 | 134 | 1011712 | `3B1426220E7B9C5B85D1A7C5FBE9853EF6211CD82D3FA19FDD6737312B95153D` |
| qemu-power | 0/0/0 | 134 | 1014784 | `986F67561BBD9B7DE6B1EFAE3680AB0B434DCFF3AC3171E9044CDC53A4D2E213` |

Размеры production совпали с FIX, SHA изменились при новой компиляции; не заявляется идентичность образов. Логи `../runtime-checks/os-63-rust-a1/{default,qemu-power}-{check,test,bootimage}.log`, results.json.

### Реальная регрессия прежней системы

128/256 MiB новой power из target/os-63-rust-a1 (1014784 B, SHA выше); QEMU pc/TCG, -snapshot -nic none, headless QMP observer (реальные PS/2 send-key и read-only VGA 2000 u16/ELF registry+clock). Оба script/QEMU exit0 с первой попытки, без гостевой диагностики/изменения RAM. Exact menu4, initial two named Future desktop ID0/token0x80 и clock ID1/token0x101. Menu idle5.078 s keys0 seq1→6, polls2/1→7/6 обе, VGA diff только index63. Help27 unique/ps dedicated, dir empty → edit example.txt **Unknown command. Try help.** → dir empty: буфер не exposed, файл не создаётся. Три точные строки echo rrrrrrrr, sssssaaa, xxxyyyzzz без потери повторов. Tab p→ps actual registry bracket; через5.062 s no keys clock polls11→16, все слова Terminal exact, printed ID/label stable. Ps polls195/11→205/16 (128),197/11→207/16 (256), Usage: ps при лишнем аргументе. RAMFS hello.txt=Hello SadulOS! dir1/14 сохраняется через приложения.

Manager entry375/20→378/22 (128),377/20→380/22 (256) after2.15s, same IDs/tokens, actual registry bounds, bounded VGA diff [63,716,796] / [63,715,716,796]; R379/22,381/22 diff[716]; Esc retained selection, menu header-only idx63. Calculator 6*7→42 с сохранением выражения при clock patch idx63; Info mem120/248 MiB, Ticks459→459→476 только R; hidden Terminal draft/color0a/caret70 2.15s exact all VGA words, b вставляет abc. Mem126255104/260472832 B, final two Waiting IDs/tokens polls509/29 (128),511/29 (256). Cleanup QMP quit после наблюдения (не power test). Own external logs `../runtime-checks/os-63-rust-a1/{gui-128-a1.log,gui-256-a1.log,observe63.py}`, 8 raw VGA frames ×4000 B. Новая core functionality подтверждается actual guest unit tests, экран/сеансы/сохранение появятся в последующих карточках; физическая PS/2 клавиатура и hardware burst не испытаны.

Все семь прежних demo SHA совпали до/после; runtime.bin исторический, новые local demo не создавались. Не изменены старые ветки, Cargo/lock/config/heap, RAMFS, executor, клавиатура, production screen/команды. Обе diff проверки чисты; независимая приёмка завершена.

### Независимая приёмка OS-63

**Lead ОДОБРЕНО; Review PASS (134+134, 24/24+24/24)**. Fresh независимый target OS-63-Review-a1, полные блоки обоих профилей: 129 прежних +5 уникальных [ok], все6 exit0, SHA/bytes точно совпали с таблицей выше. Проверены RED E0432/101 обе версии, фактическое исходное/черновик 1048 B, exact printable ASCII/0..512, отказ 513/invalid/cursor без мутации, safe shifts/space/Full/reuse/dirty inverse, отсутствие heap/unsafe/новых задач/экрана/сеанса. Lead отдельно подтвердил bounds, size, source scope, все имена и актуальные исторический OS62/исправленный FIX SHA.

На собственной свежей power Review обе 128/256 ВМ 24/24 с первой попытки, оба QEMU/observer exit0, 20 raw VGA frames ×4000 B: menu4/order/cyclic no Editor, exact help27, edit Unknown command и dir unchanged. Real ps ID0/1 registry bounds, clock no keys, Terminal all VGA hidden clock/draft/caret/color0a, 12 exact numbered echo и latest8 history, insertion abc, RAMFS keep63 retained, Manager same actual IDs/rows/R/idle/Esc, Calc42, Info/R/mem120/248. Final desktop polls646/647, clock16 both, ID0/token128 ID1/token257 Waiting; read-only actual FIX ring drained before(0,0,0,0) → after(56,56,0,0) обе, no rejected/reset. Логи `../runtime-checks/OS-63-Review-a1/{build.log,audit-128-regression.txt,audit-256-regression.txt,observe63-review.py,vga-*}`. Lead независимо сверил raw VGA и протокол Rust, both diff checks0, all seven old SHA unchanged. Coordinator разрешил завершение карточки.


## OS-64

Основа — принятая OS-63 `52c7953989932d4de082c9bb514efeb4e985684e`, ветка `feature/os-64-editor-navigation`, 134 прежних [ok] в каждом профиле. Source только src/editor.rs и новый src/editor/layout.rs. Ни экран, ни Session/RAMFS/edit пока не доступны.

### RED и визуальная раскладка

До реализации добавлены четыре actual guest test_cases в существующий editor.rs. Fresh `target/os-64-rust-red-a1`, оба cargo test --lib --offline --locked с безопасным runner **101/101**, E0432 unresolved Navigation/ROW_WIDTH/TEXT_ROWS, E0599 отсутствующих cursor_cell/row_count/row_bytes/move_cursor (и производные ошибки enum variants); guest не запускалась. Логи `../runtime-checks/os-64-rust-red-a1/{default,qemu-power}-red-test.log`, results.json.

Pure layout.rs, ROW_WIDTH=64, TEXT_ROWS=9. Нулевая строка/колонка = position/64, position%64; max_row=len/64 включает допустимый EOF. row_count=len/64+1; row_bytes(row) возвращает только фактический slice без padding/CR/LF, пустой slice для EOF-only, None при row>=row_count до умножения. При 512 байтах cursor512=(8,0), девятая строка не часть текста. Navigation enum Left/Right/Up/Down/Home/End, move_cursor(bool changed): горизонтально stop0/len, Home start=row*64, End min(start+63,len) (full row col63, exact-boundary EOF следующая row col0). Up к предыдущей строке same col, Down к следующей row same col либо min(...,len) для короткой последней; верхний/нижний край no-op, после clamp используется новая реальная колонка (no sticky desired column). Только поле cursor меняется; исходный/черновик, len, fixed size1048 B, dirty по содержимому как OS63; no heap/unsafe/new data storage.

Четыре новых guest [ok]:
- editor_layout_maps_every_cursor_and_reads_exact_rows_including_eof: позиции0/63/64/127/511/512 и все513 valid positions, exact row/col inverse; длины0/1/63/64/65/127/130/511/512, concat used rows exact original (printable ASCII incl spaces), EOF-only, out-of-range и usize::MAX.
- editor_horizontal_home_end_respect_row_boundaries_and_eof: left/right crossing 63→64 и511→512, Home/End full row63/127, EOF/current row, edge noops и короткая строка.
- editor_vertical_navigation_clamps_short_row_and_uses_actual_column: 63→127→130 (row2 col2) →66→2, clamp не sticky, Home128/End130, len64 cursor63 Down64/Up0, len512 EOF512 Up448/Down512, empty all no-op.
- editor_navigation_preserves_original_draft_length_and_both_dirty_states: 200 последовательных движений clean и 200 dirty после вставки в середину, exact original/draft/len/no CR/LF/padding/dirty invariant, reconstructed buffer exact; inverse delete restores clean. Guest size_of=1048 B.

Fresh `target/os-64-rust-a1` полный README block, 138 уникальных [ok] в каждом профиле=134 старых+4 новых, sets equal, no removed tests. Все6 exit0, SHA сняты сразу после каждой сборки:

| Профиль | check/test/bootimage | [ok] | Размер, B | SHA256 |
|---|---|---:|---:|---|
| default | 0/0/0 | 138 | 1011712 | `3B1426220E7B9C5B85D1A7C5FBE9853EF6211CD82D3FA19FDD6737312B95153D` |
| qemu-power | 0/0/0 | 138 | 1014784 | `986F67561BBD9B7DE6B1EFAE3680AB0B434DCFF3AC3171E9044CDC53A4D2E213` |

Оба production размера/SHA в точности совпали с OS63 (core navigation не подключена к производственному UI). Логи `../runtime-checks/os-64-rust-a1/{default,qemu-power}-{check,test,bootimage}.log`, results.json.

### Реальная регрессия до подключения Editor

Own 128/256 новая power target/os-64-rust-a1 с SHA выше, QEMU pc/TCG -snapshot -nic none, headless read-only QMP/VGA/ELF, real PS/2, обе script/QEMU exit0 first attempt. Menu4 idle5.078s keys0 seq1→5, actual desktop/clock polls2/1→6/5, full 2000 u16 diff только63. Help27 unique/help ps, edit example.txt Unknown command и dir0 before/after; 3 повторных echo exact, p+Tab→ps actual registry. Ps196/11→206/16 обе (5.062s no keys, actual Waiting clock11→15 до второй команды и полное VGA равенство; printed counters within registry bounds), Usage: ps. RAMFS hello.txt=Hello SadulOS! dir1/14 across Esc, Manager actual same ID0/1 entry376/20→379/22 Idle2.15s diff[63,716,796], R380/22 diff[715,716], Esc header-only63. Calc42 expression/clock-only63, Info Ticks461→461→476 (128),460→460→477 (256) только R, boot120/248 MiB. Terminal color0a/caret/draft unchanged2.15s, insertion b→abc, mem120/248, final two live Waiting IDs0/1 tokens0x80/0x101 polls510/29 both. 8 raw VGA frames ×4000 B, observer and logs `../runtime-checks/os-64-rust-a1/{gui-128-a1.log,gui-256-a1.log,observe64.py}`. QMP quit cleanup after observation. Actual navigation tested in guest unit cases, no Editor exposure or UI claims. All seven existing demo SHA unchanged, runtime.bin historical, no new demo. Physical hardware/Editor UI not tested here; no extensions beyond card.

### Независимая приёмка OS-64

**Lead ОДОБРЕНО; Review PASS (138+138, 24/24+24/24)**. Fresh независимый target OS-64-Review-a1, полные блоки обеих конфигураций: 134 прежних +4 actual navigation tests [ok], all6 exit0, все production bytes/hash совпали с таблицей и OS63. RED101/101 absent API, layout и guarded row_bytes, all513 position roundtrip, width64/EOF9, horizontal/vertical clamp/Home/End, exact both dirty states and row concat/no padding, 1048 B, no heap/unsafe/memory change; Lead подтвердил отсутствие блокирующих дефектов.

Своя свежая power 128/256 МиБ, real PS/2/VGA 24/24+24/24 first attempts, оба observer/QEMU exit0; 20 raw VGA frames ×4000 B. Menu4/help27, edit Unknown command и dir unchanged, 12 exact numbered echoes/latest8, clock/ps actual registry, hidden Terminal draft/color/caret insertion abc, Calculator42, Info/R/mem120/248, Task Manager live bounded rows/R/Esc and same two tasks, RAMFS retained. Final desktop polls648 и clock16 обе, ID0/token128, ID1/token257 Waiting; actual FIX ring drained head/tail/rejected/reset before(0,0,0,0) → after(56,56,0,0), no loss/reset. Logs `../runtime-checks/OS-64-Review-a1/{build.log,audit-128-regression.txt,audit-256-regression.txt,observe64-review.py,vga-*}`. Seven old SHA exact, prior OS63 CHECKS prefix unchanged, approved scope and diff checks0. Coordinator разрешил завершение карточки.


## OS-65

Основа — принятая OS-64 `e592c8643e891d56ba31aebea73a7134414351d7`, ветка `feature/os-65-editor-session`, 138 прежних [ok] в каждом профиле. Единственный Shell/RAMFS, source только editor.rs, ramfs.rs, ramfs/name.rs, shell.rs. Исторический OS62 runtime.bin не изменяется. В OS65 добавлен сеанс, но ещё нет GUI, команды edit или событий F2.

### RED и границы сеанса

До production добавлены шесть фактических guest test_cases. Fresh `target/os-65-rust-red-a1`, cargo test --lib --offline --locked в обоих профилях с безопасным runner **101/101**: E0432/E0425 отсутствует EditorSession, E0599 отсутствуют RamFs::save_editor и Shell::open_editor/save_editor (14 errors в каждом); guest не запустилась, отсутствующие API, без искусственного падения. Логи `../runtime-checks/os-65-rust-red-a1/{default,qemu-power}-red-test.log`, results.json.

EditorSession владеет Name, EditorBuffer (два fixed 512 B массива + длины/курсор, неизменный 1048 B) и is_new. Name::parse прежняя валидация (1..24 ASCII, исходное написание, case-insensitive lookup), минимальная crate visibility. RamFs::editor_source возвращает actual stored Name и occupied slice, который копируется в EditorBuffer при открытии; ссылок на каталог в сеансе нет. Только NotFound даёт NEW (requested spelling, empty buffer); invalid name/error возвращаются без изменений. Закрытие/drop не пишет. Shell open_editor/save_editor делегируют своему существующему files, новому store/session field/командам/окнам не добавлено.

Одна операция save_editor принимает валидированный typed Name, проверяет размер ≤512 и все bytes printable ASCII 0x20..0x7e до изменения. NEW — vacant (duplicate→AlreadyExists, full→Full), затем один готовый File push, включая пустой; резерв 16 не расширен. Existing — find (missing→NotFound, не создать снова), именно текущий slot и Name сохраняются, copy used bytes+len на месте даже при full16; остальные файлы/порядок не меняются. Только после Ok session.mark_saved копирует draft в original, сохраняет cursor/name/draft и clears is_new; Err оставляет все поля. Нет fallible touch→write, старые команды и семантика write не менялись. Owner один; нет параллельных операций/recreate identity tracking, NEW collision и existing missing явные ошибки. Оригинальный текст в редакторе independent copy, dirty по содержимому.

Шесть новых guest [ok]:
- editor_session_opens_owned_existing_and_new_without_catalogue_mutation: mixed case Note.txt/NOTE.TXT сохраняет actual spelling, точные пробелы, independent owned buffers, NEW empty не создаёт; invalid names, drop dirty existing/NEW byte-exact, source FS changed/dropped owned copy сохраняется.
- editor_session_saves_empty_new_once_and_repeated_edits_keep_slot_and_baseline: empty NEW no catalogue change until save, one file, repeated empty/current save exact no dup, " x " incl spaces, cursor1 retained, baseline clean, inverse edit restores saved dirty=false.
- editor_session_replaces_existing_full_directory_in_place_at_512_bytes: 16 slots, nonzero backing tails у остальных, H from h; exact 512 replacement incl spaces/tilde, same address/spelling/order/tail data of other 15, shorten to511 and re-save, cursor retained.
- editor_session_full_failure_preserves_every_file_field_and_draft_then_retries: 17th fails Full, compare catalogue reservation/address/count/name spelling/order/len/all initialized data bytes including tails and session name/new/len via slices/draft/original/cursor/dirty; free one and retry succeeds preserving draft/cursor, others exact.
- editor_session_collision_missing_and_invalid_save_preflight_preserve_bytes: new collision case-insensitive AlreadyExists, old deleted NotFound no recreate; 513→TooLarge, every nonprintable byte→InvalidText for new/existing before mutation; full initialized file fields and session unchanged on error.
- shell_editor_session_shares_command_ramfs_without_a_second_store: actual Shell touch/write/type/dir and owned session opened via same Shell; unsaved draft invisible, save immediately visible to type, empty new/repeat and discard, exact two entries. События F2/Esc и edit будут подключены позже.

Fresh `target/os-65-rust-a1`, полный README block, 144 уникальных [ok] в каждом профиле=138 старых+6 новых, sets equal, no removed tests. Все6 exit0, SHA сняты сразу после каждой сборки:

| Профиль | check/test/bootimage | [ok] | Размер, B | SHA256 |
|---|---|---:|---:|---|
| default | 0/0/0 | 144 | 1011712 | `2C2E6B1CF5DC7D6AEF7CE0FC740F4F9AB85C47EEA40CA4D449F0EC8EF5319F1D` |
| qemu-power | 0/0/0 | 144 | 1014784 | `0668FA50C4F4D809F2E75BD3322DAD31CBEBEBFDE4F978FAE825F60FE6DCD0BF` |

Логи `../runtime-checks/os-65-rust-a1/{default,qemu-power}-{check,test,bootimage}.log`, results.json. API пока не вызывается production routing, проверен реальными guest tests, ожидаемые dead_code warnings until next cards.

### Реальная регрессия до подключения Editor

Own новая power 128/256, QEMU pc/TCG -snapshot -nic none, headless read-only QMP/VGA/ELF, real PS/2, обе VM/observer exit0 first try. Menu4 idle5.062s keys0 seq1→5, actual desktop/clock polls2/1→6/5, full2000 u16 diff только63. Help27 unique/help ps, edit example.txt Unknown command и dir0 before/after, 3 repeated echo strings exact, p+Tab→ps. Ps desktop196→207 (128)/206 (256), clock11→16, 5.078s keys0 actual clock polls11→16, все2000 u16 Terminal equal, printed counts within registry bounds; ps extra Usage. RAMFS hello.txt=Hello SadulOS! dir1/14 across Esc, Task Manager actual same ID0/1 entry377/20→380/22 (128),376/20→379/22 (256), after idle only [63,715,716,796] / [63,716,796] changed, R381/22 and380/22 within rows (no seq delta), Esc menu clock-only63. Calc42/clock-only63, Info Ticks480→480→496 both, R-only, mem120/248 MiB. Terminal color0a/caret/draft unchanged2.15s, insertion b→abc, final same two actual Waiting IDs0/1 tokens0x80/0x101 polls512/30 and511/30. 8 raw full VGA frames ×4000 B, observer+logs `../runtime-checks/os-65-rust-a1/{observe65.py,gui-128-a1.log,gui-256-a1.log,vga-*}`. QMP quit cleanup after observation. All seven existing demo SHA unchanged; no new demo. No Editor UI/physical hardware claim: current session save/open verified in guest test and actual production legacy PS2/VGA preserved, input activation and dialogs only later cards.


### Независимая приёмка OS-65

**Lead ОДОБРЕНО; Review PASS (144+144, 24/24+24/24)**. Fresh независимый target OS-65-Review-a1, полные блоки обоих профилей: 138 прежних +6 новых actual guest tests [ok], all6 exit0, все production bytes/hash совпали с таблицей. Lead/Review сверили untouched legacy API, typed Name and owned session, single Shell RAMFS, preflight then exact in-place replace/new append, no reference across events, content dirty and saved baseline, full catalogue failure atomic (all initialized backing fields/tails, order/capacity/pointer), session unchanged; RED отсутствующие API101/101, no fake tests, no defects.

Своя свежая power 128/256 real PS/2/VGA 24/24+24/24 first attempts, оба observer/QEMU exit0; 20 raw full VGA frames ×4000 B. Menu4 cyclic both/help27/edit unknown без мутации, clock seq1→2 only index63, ps exact actual desktop0 Running85 and clock1 Waiting2, terminal clock hidden all words identical; 12 exact numbered echoes/latest8, palette0a/caret/draft insertion abc. Manager real same IDs polls566/12, idle diff[63,716,796], R569/13, Esc header-only63; Info mem120/248 MiB/clock[62,63]/R Ticks250→267, Calculator42 and expression retained/clock only63. RAMFS check65.txt=keep65 dir1/6 after all apps. Final desktop644/clock16 both, ID0/token128 and ID1/token257 Waiting; actual FIX ring drained head/tail/rejected/reset before(0,0,0,0) → after(56,56,0,0), no loss/reset. Logs `../runtime-checks/OS-65-Review-a1/{build.log,audit-128-regression.txt,audit-256-regression.txt,observe65-review.py,vga-*}`. Seven old SHA exact, OS63/64 CHECKS prior sections exact prefix, diff checks0. Coordinator разрешил завершение карточки.


## OS-66

Основа — принятая OS-65 `fdae13139a4c91be28850c95bc4d793175a0827a`, ветка `feature/os-66-editor-window`, 144 прежних [ok] в каждом профиле. Source only editor.rs, editor/view.rs, desktop.rs, vga_buffer.rs (последний только test). Render component фактического EditorSession, без нового Screen/маршрутизации, edit, F2/Esc-handlers до OS67.

### RED и VGA-компонент

До production добавлены пять actual guest VGA test_cases. Fresh `target/os-66-rust-red-a1`, cargo test --lib --offline --locked в обоих профилях с безопасным runner **101/101**: E0599 отсутствуют Desktop::render_editor и BufferError::message, 15 errors in each. Guest не запускалась из-за отсутствующих API, без artificial failure. Логи `../runtime-checks/os-66-rust-red-a1/{default,qemu-power}-red-test.log`, results.json.

Desktop::render_editor(&self, &EditorSession, Option<&'static str>) использует один with_frame, общий draw_base/draw_clock (row0 x56..63), palette ground0x17/face0x70/cyan0x30/shadow0x00. Новый editor/view.rs получает immutable session и Frame, не меняет модель/FS, не держит ссылки/lock между вызовами, не читает RTC/ввод. Window(5,4,70,17), border x5..74/y4..20 и offset shadow, title x36,row4, File: x8,row6 + actual stored Name x14 (max24). Text area (8,7) width64×height9, очищается целиком 576 display cells; row_bytes used slices exact (никаких текстовых padding/CR/LF); cursor actual glyph или blank с cyan bg0x30 вместо 0x70, position512=(8,15), ровно одна программная marker cell. Сокращение/смена имени и положения перерисовывает хвосты/старый атрибут. Row17 x8 error (max48 cells) > MODIFIED when dirty > NEW when clean new > SAVED when clean existing; счетчик x62 len/512, без перекрытия. BufferError::message returns Full from actual rejection, Invalid text/position; actual RAMFS error unchanged. Footer y24 x1 "F2 Save", x28 "Esc Close". Shared formatter field now crate visible, no heap/scroll/second writer lock/new task. Existing hide_hardware_cursor disables CRTC0x0a bit5 once on desktop startup; no renderer toggles. Старый Screen enum и клавиатурный маршрут не меняются.

Пять новых actual QEMU guest [ok]:
- editor_window_draws_all_512_bytes_and_eof_and_min_max_names_in_guest_vga: actual NEW empty/min1 name and stored max24 with 512 printable bytes pattern, full 2000 u16 exact expected chars/attributes incl all border/shadow/panel/name/tail/footer, EOF blank cursor(8,15) attr30, saved content/model unchanged.
- editor_window_replaces_full_frame_with_short_text_and_moves_software_cursor: full512→63 retains original and file until save, actual space attr30 at x8,y7 then move to A x9, old cursor/shortened rows clear attr70, exact full2000 compare each, SAVED after save then new short name erases previous long/status.
- editor_window_status_and_count_follow_actual_new_modified_full_saved_and_errors: real session NEW→MODIFIED/1→512/512, real 513th rejected BufferError::Full ("Full"), no catalogue mutation; real RAMFS full16 save failure ("Directory full"), session unchanged, free slot save then SAVED. All render comparisons full 2000 words.
- editor_component_clock_patch_uses_shared_header_and_keeps_all_other_words: actual rendered component, explicit shared Desktop::update_clock patch (current Screen Menu, not fake Editor routing), 12:34:56→23:45:07→--:--:--, exact 2000 words and same-clock no-op, only x56..63 attrs70 can change, session/FS immutable.
- editor_frame_keeps_console_writer_and_hidden_crtc_cursor: actual guest port0x3d4/0x3d5 read CRTC cursor start before/after existing hide_hardware_cursor, bit5 set and other bits/selected index preserved; render + shared clock patch keeps hidden register, writer column12/color0a and software cursor blank attr30 next attr70.

Fresh `target/os-66-rust-a1`, полный README block, 149 unique [ok] в каждом профиле=144 old+5 new, sets equal, no removed tests. Все6 exit0, SHA сняты сразу после каждой сборки:

| Профиль | check/test/bootimage | [ok] | Размер, B | SHA256 |
|---|---|---:|---:|---|
| default | 0/0/0 | 149 | 1011712 | `77F23EF7D9115116FF069D56D03155EE2222741EB82B51A2C320384EC1DF44F3` |
| qemu-power | 0/0/0 | 149 | 1014784 | `DB825A0AC9A9B30720C676A5740ED93DC95DC072931258982DB1F9BEA241B9D4` |

Логи `../runtime-checks/os-66-rust-a1/{default,qemu-power}-{check,test,bootimage}.log`, results.json. Renderer component in test guest real VGA/CRTC, no visible Editor in current production boot; expected dead_code until integration.

### Реальная регрессия до подключения Editor

Own новая power 128/256, QEMU pc/TCG -snapshot -nic none, headless read-only QMP/VGA/ELF, real PS/2, обе VM/observer exit0 first try. Menu4 idle5.078/5.063s no keys seq1→5, desktop/clock actual polls2/1→6/5, full2000 u16 diff only63. Help27 unique/help ps, edit example.txt Unknown command и dir0 before/after, 3 repeated echo strings exact, p+Tab→ps. Ps desktop196→207 (128)/206 (256), clock11→16, 5.062s no keys actual clock polls11→16 and all2000 Terminal words equal, registry bounds and Usage. RAMFS hello.txt=Hello SadulOS! dir1/14 across Esc, Task Manager actual IDs entry376/20→379/22 (128),375/20→378/22 (256), idle diff[63,716,796] both; R382/23 (128 concurrent clock seq22→23, diff[63,715,716,796]),379/22 (256 diff[716]), Esc menu-only clock. Calculator42/clock-only63, Info Ticks479→479→495 /481→481→495, R-only, mem120/248 MiB. Terminal color0a/caret/draft unchanged2.15s, insertion b→abc, final same two actual Waiting IDs0/1 tokens0x80/0x101 polls511/30 and510/30. 8 full raw VGA frames ×4000 B, observer+logs `../runtime-checks/os-66-rust-a1/{observe66.py,gui-128-a1.log,gui-256-a1.log,vga-*}`. QMP quit cleanup after observation. All seven existing demo SHA unchanged; no new demo. No physical hardware test or Editor interactive claim: component real guest checks here; opening/editor keys/dialogs and integrated live clock OS67.


### Независимая приёмка OS-66

**Lead ОДОБРЕНО; Review PASS (149+149, 24/24+24/24)**. Fresh независимый target OS-66-Review-a1, полные блоки обоих профилей: 144 прежних +5 actual guest tests [ok], all6 exit0, все production bytes/hash совпали с таблицей. RED E0599 absent renderer/error API101/101, реальные VGA проверки all2000 chars/attrs 0/512, min/max Name, border/shadow/panel, 9×64, software cursor actual glyph and blank including EOF512, shrink removes tails/old attrs, states/count/F2/Esc, actual Full and Directory full/retry SAVED, shared clock-only 8 cells, real CRTC0x0a bit5 and Writer stable. Lead/Review подтвердили отсутствие дефектов и соблюдение scope.

Своя свежая power 128/256 real PS/2/VGA 24/24+24/24 first attempts, оба observer/QEMU exit0; 20 raw full VGA frames ×4000 B. Menu4 cyclic both/help27/edit unknown без мутации, clock seq1→2 only index63, ps exact actual desktop0 Running85 and clock1 Waiting2, terminal clock hidden all words identical; 12 exact numbered echoes/latest8, palette0a/caret/draft insertion abc. Manager same actual IDs/polls571/12, idle diff[63,716,796], R574/13, Esc header-only63; Info mem120/248 MiB/clock-only63/R Ticks250→267, Calculator42 and expression retained/clock only63. RAMFS check66.txt retained dir/type after all apps. Final desktop650/clock16 both, ID0/token128 and ID1/token257 Waiting; actual FIX ring drained head/tail/rejected/reset before(0,0,0,0) → after(56,56,0,0), no loss/reset. Logs `../runtime-checks/OS-66-Review-a1/{build.log,audit-128-regression.txt,audit-256-regression.txt,observe66-review.py,vga-*}`. Seven old SHA exact, OS63–65 CHECKS prior sections exact prefix, diff checks0. Coordinator разрешил завершение карточки.
