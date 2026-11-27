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
