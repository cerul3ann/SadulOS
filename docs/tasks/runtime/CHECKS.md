# Этап 5: протокол проверок

## OS-53

База: `fa62935454f9a80e7649e7c8d89b7516f9ac45aa`, локальная ветка `feature/os-53-runtime-baseline`. На входе: 29 подготовленных путей (общий реестр, три реестра этапов, 25 карточек). Исполняемый код и настройки ядра не изменены.

### Исходные образы

SHA256 сняты до работы и сверены после испытаний. Ни один файл в `demo/` не изменялся.

| Файл | Байт | SHA256 |
|---|---:|---|
| `baseline.bin` | 780800 | `98A78D6EFA97098469CF1398F757E47EDA06DE05ED773806392D68D78457546C` |
| `desktop-fixed.bin` | 876032 | `96798290B85AA02759F1DEC6177D89B60186184EA9FFF3147F2056E3C467B714` |
| `desktop.bin` | 875520 | `5AA5ADBFCEDD15E76CB130AF501AAA7F7619A69021D9C65491DB7D10320E1CE0` |
| `kernel.bin` | 845824 | `08F5C55A4254FF19F161603E61649C42E431B870FAD890AD4537153E025277BA` |
| `ramfs.bin` | 1032704 | `39B9C6B03666D35ADBAF96C3351EC9E1322C5D84508E94580F6FCE0ED5C7714F` |
| `terminal.bin` | 983552 | `30CE475B552678E53A380E0007A880F61CEC7ADA3EFA0F1423BDB7479123FF9B` |

### Офлайн-сборка и тесты

Инструменты: rustc 1.103.0-nightly (1e69bab43, 2026-12-19), cargo 1.103.0-nightly (27b02cce6, 2026-12-18), bootimage 0.10.5, QEMU 11.2.0 (v11.2.0-12142-g6a538989ad). Новый `CARGO_TARGET_DIR=target/os-53-rust-a1`; выполнены команды из [README](../../../README.md#проверка-в-изолированных-вм), с `-snapshot -nic none` у каждого тестового гостя. Хеш считан сразу после соответствующей сборки.

| Профиль | Код check / test / bootimage | Успешные тесты | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0 / 0 / 0 | 99 | 1029632 | `AE5F250075C1E03A87E532EF1FC8F41FFE8F061699806CFF2A65CA935C68A9EE` |
| qemu-power | 0 / 0 / 0 | 99 | 1032704 | `39B9C6B03666D35ADBAF96C3351EC9E1322C5D84508E94580F6FCE0ED5C7714F` |

<details><summary>Имена 99 пройденных тестов в каждом профиле</summary>

- `blog_os::calculator::tests::arithmetic_is_checked_and_requires_exactly_two_decimal_operands`
- `blog_os::calculator::tests::input_is_bounded_editable_and_reusable_after_every_answer`
- `blog_os::cpu::tests::model_order_flags_and_display_boundaries`
- `blog_os::cpu::tests::unavailable_leaves_are_not_queried`
- `blog_os::desktop::tests::calculator_window_edits_clears_and_reopens_in_guest_vga`
- `blog_os::desktop::tests::info_displays_boot_mib_and_replaces_long_fields_without_scrolling`
- `blog_os::desktop::tests::info_samples_real_timer_only_on_entry_and_refresh`
- `blog_os::desktop::tests::menu_cycles_and_keeps_selection_after_every_app`
- `blog_os::desktop::tests::menu_draws_all_three_choices_in_guest_vga`
- `blog_os::interrupts::test_breakpoint_exception`
- `blog_os::interrupts::tick_counter_advances_once_per_increment`
- `blog_os::ramfs::name::tests::preserves_spelling_and_compares_complete_ascii_names`
- `blog_os::ramfs::name::tests::rejects_invalid_names_without_trimming_or_truncating`
- `blog_os::ramfs::tests::copy_owns_exactly_the_occupied_prefix_of_empty_short_and_full_files`
- `blog_os::ramfs::tests::copy_preflights_every_error_before_changing_a_full_directory`
- `blog_os::ramfs::tests::deletion_clears_hidden_tail_and_preserves_survivor_order`
- `blog_os::ramfs::tests::empty_table_has_space_for_sixteen_files`
- `blog_os::ramfs::tests::fixed_table_reuses_its_storage_and_rejects_seventeenth_file`
- `blog_os::ramfs::tests::full_directory_rename_is_in_place_and_errors_are_atomic`
- `blog_os::ramfs::tests::instances_are_independent_and_dropped_storage_is_reusable`
- `blog_os::ramfs::tests::listing_borrows_names_and_actual_lengths_in_slot_order`
- `blog_os::ramfs::tests::lookup_and_errors_preserve_full_table_and_original_spelling`
- `blog_os::ramfs::tests::one_hundred_file_lifecycles_keep_counts_bytes_data_and_reservation`
- `blog_os::ramfs::tests::text_replacement_checks_bounds_before_changing_either_file`
- `blog_os::rtc::tests::bounded_uip_mode_and_midnight_rollover_need_two_complete_samples`
- `blog_os::rtc::tests::fake_source_decodes_binary_bcd_and_twelve_hour_boundaries`
- `blog_os::rtc::tests::invalid_bcd_clock_and_calendar_fields_do_not_escape`
- `blog_os::shell::style::valid_hex_pairs_and_reset_have_no_blink`
- `blog_os::shell::tests::banner_names_the_console_and_fits_one_ascii_row`
- `blog_os::shell::tests::calculator_and_menu_reject_bad_inputs_without_leaving_terminal`
- `blog_os::shell::tests::color_and_neofetch_reject_invalid_arguments`
- `blog_os::shell::tests::copied_file_keeps_its_text_after_other_commands`
- `blog_os::shell::tests::cpu_sysinfo_reject_extra_arguments_without_a_report`
- `blog_os::shell::tests::date_time_reject_arguments_without_accessing_the_clock`
- `blog_os::shell::tests::delete_and_rename_validate_arity_and_preserve_files_on_error`
- `blog_os::shell::tests::editor_bounds_and_completion_preserve_suffix_and_draft`
- `blog_os::shell::tests::editor_history_restores_draft_position_and_only_enter_records`
- `blog_os::shell::tests::every_help_topic_is_unique_ascii_and_fits_vga`
- `blog_os::shell::tests::file_commands_create_and_list_without_replacing_duplicates`
- `blog_os::shell::tests::file_demo_sequence_survives_clear_and_stays_out_of_another_shell`
- `blog_os::shell::tests::help_topic_errors_and_version_are_distinct`
- `blog_os::shell::tests::history_caps_nine_commands_to_the_latest_eight`
- `blog_os::shell::tests::history_keeps_order_from_empty_to_multiple_wraps`
- `blog_os::shell::tests::history_overwrites_a_full_length_entry_without_showing_stale_bytes`
- `blog_os::shell::tests::history_preserves_command_text_and_skips_blank_and_history_queries`
- `blog_os::shell::tests::line_accepts_printable_ascii_boundaries`
- `blog_os::shell::tests::line_clear_is_idempotent_and_reuses_the_buffer`
- `blog_os::shell::tests::line_pop_handles_empty_and_single_byte`
- `blog_os::shell::tests::line_pop_reopens_one_slot_in_a_full_line`
- `blog_os::shell::tests::line_rejects_nonprintable_bytes_with_free_capacity`
- `blog_os::shell::tests::line_rejects_the_73rd_byte_without_changing_content`
- `blog_os::shell::tests::menu_returns_one_action_without_a_prompt_and_preserves_history`
- `blog_os::shell::tests::parse_command_without_argument_trims_edge_spaces`
- `blog_os::shell::tests::parse_empty_and_space_only_lines`
- `blog_os::shell::tests::parse_only_uses_literal_spaces`
- `blog_os::shell::tests::parse_preserves_inner_spaces_in_the_argument`
- `blog_os::shell::tests::parse_returns_subslices_of_its_input`
- `blog_os::shell::tests::power_rejects_arguments_without_dispatch_or_port_access`
- `blog_os::shell::tests::shell_accepts_mem_and_keeps_the_boot_snapshot`
- `blog_os::shell::tests::shell_accepts_ticks_and_restores_prompt`
- `blog_os::shell::tests::shell_backspace_only_erases_accepted_characters`
- `blog_os::shell::tests::shell_blank_input_is_silent_and_unknown_commands_do_not_block_echo`
- `blog_os::shell::tests::shell_clear_requests_a_clean_screen_then_one_prompt`
- `blog_os::shell::tests::shell_commands_report_only_supported_commands_and_preserve_arguments`
- `blog_os::shell::tests::shell_enter_resets_the_line_and_prompts_once_per_enter`
- `blog_os::shell::tests::shell_mem_rounds_mib_down_at_binary_boundaries`
- `blog_os::shell::tests::shell_rejections_do_not_change_the_line_or_output`
- `blog_os::shell::tests::shell_writes_reads_replaces_and_clears_text`
- `blog_os::shell::tests::terminal_calc_checks_exact_length_and_uses_window_arithmetic`
- `blog_os::shell::tests::uptime_command_validates_arguments_and_has_help`
- `blog_os::stats::tests::summarize_adds_usable_ranges_and_skips_reserved_memory`
- `blog_os::stats::tests::summarize_handles_empty_map_and_empty_regions`
- `blog_os::stats::tests::summarize_keeps_addresses_and_lengths_above_four_gibibytes`
- `blog_os::stats::tests::summarize_rejects_an_overflowing_total`
- `blog_os::stats::tests::summarize_rejects_reversed_usable_ranges`
- `blog_os::stats::tests::summarize_rejects_unrepresentable_usable_addresses_only`
- `blog_os::task::keyboard::tests::one_key_goes_to_one_screen_and_both_escape_forms_return`
- `blog_os::task::keyboard::tests::ps2_left_inserts_in_middle_instead_of_appending`
- `blog_os::task::keyboard::tests::set1_decodes_arrows_escape_enter_backspace_and_shift_r`
- `blog_os::uptime::tests::converts_adjacent_ticks_at_minute_hour_day_and_u64_max`
- `blog_os::vga_buffer::frame_clips_coordinates_text_and_rectangles`
- `blog_os::vga_buffer::frame_leaves_console_position_and_color_untouched`
- `blog_os::vga_buffer::frame_window_preserves_neighbors_and_draws_offset_shadow`
- `blog_os::vga_buffer::terminal_accents_keep_four_to_one_contrast_on_all_backgrounds`
- `blog_os::vga_buffer::test_clear_screen_clears_all_cells_and_resets_column`
- `blog_os::vga_buffer::test_erase_last_erases_one_cell_and_reuses_column`
- `blog_os::vga_buffer::test_erase_last_respects_column_bounds`
- `blog_os::vga_buffer::test_println_many`
- `blog_os::vga_buffer::test_println_output`
- `blog_os::vga_buffer::test_println_simple`
- `blog_os::vga_buffer::test_prompt_writes_four_cells_and_restores_writer_color`
- `blog_os::trivial_assertion`
- `basic_boot::test_println`
- `heap_allocation::large_vec`
- `heap_allocation::many_boxes`
- `heap_allocation::many_boxes_long_lived`
- `heap_allocation::simple_allocation`
- `should_panic::should_fail`
- `stack_overflow::stack_overflow`

</details>

### Гостевая клавиатура и экран

На сохранённом `demo/ramfs.bin` независимо загружены QEMU PC/TCG с 128 и 256 МиБ, `-snapshot -nic none`. Клавиши поданы как PS/2, наблюдения сделаны через 80×25 ячеек VGA, а не через вызов обработчиков ядра.

| ОЗУ гостя | Результат `mem` в Terminal |
|---|---|
| 128 МиБ | 2 региона; 126242816 байт; 120 МиБ |
| 256 МиБ | 2 региона; 260460544 байт; 248 МиБ |

Обе ВМ: в меню Terminal, Calculator, System Info; `help` вывел ровно 26 команд. В Terminal созданы `proof.txt` и текст `SadulOS`. Через Esc выбран Calculator: `6*7` → `Result: 42`. После возврата `type proof.txt` → `SadulOS`, `dir` → один файл, 7 байт. Источники измерений вне Git: `../runtime-checks/os-53-rust-a1/` (по два набора логов сборки и VGA). Эти результаты относятся к виртуальным гостям, не к физическому оборудованию.

### Независимая приёмка

Review использовал свежий отдельный каталог сборки `target/OS-53-Review-a1`. В обоих профилях `check / test / bootimage` завершились с кодами 0 / 0 / 0, по 99 успешных тестов; проверены имена тестов, размеры и совпадение обоих SHA256 с таблицей выше. В отдельном гостевом сценарии 128 и 256 МиБ пройдено по 8 из 8 групп проверок: меню, 26 команд, память, калькулятор и сохранение `review.txt` = `verify53` (1 файл, 8 байт) после Esc; обе ВМ завершились с кодом 0. Все шесть исходных хешей сохранились. Логи независимой проверки: `../runtime-checks/OS-53-Review-a1/build.log`, `guest-128-a1.txt`, `guest-256-a1.txt`. Review: PASS. Lead подтвердил отсутствие правок ядра и соответствие области задачи; Coordinator разрешил завершение карточки.


## OS-54

Основа: `f78b4479c54d46b080c7d1dd9602570b83ab626a`, ветка `feature/os-54-ready-queue`. Затронут только `src/task/executor.rs`; интерфейс вызова `spawn(Task::new(...))` из main сохранён, возвращается `bool` (неуспех при дубликате ID или исчерпании ёмкости). Существующие задачи и их уведомления при отказе не изменяются.

### RED до исправления

В отдельном `target/os-54-rust-red-a1` добавлен и запущен `repeated_wakes_schedule_one_poll` на исходном Executor. Тест сохраняет настоящий Waker; 1000 вызовов `wake_by_ref` до следующего прохода привели к panic `task_queue full: TaskId(0)` в src/task/executor.rs:90:44. `cargo --config ... test --offline --locked --lib` в QEMU (`-snapshot -nic none`) вернул 35; это ожидаемый RED. Логи: `../runtime-checks/os-54-rust-red-a1/red-test.log`, `exit.txt`.

### Механизм

100 статических атомарных слотов образуют ограниченное множество готовых задач с одним ready-битом на живую задачу. Это не FIFO: каждый ограниченный проход BTreeMap по TaskId рассматривает живую Future не более одного раза, поэтому повторное пробуждение в poll не удлиняет проход, соседняя готовая задача получает ход при ограниченной работе каждой Future. В IRQ один неблокирующий CAS записывает готовность; RawWaker содержит только числовой токен (уникальное поколение и индекс статического слота) и не владеет объектом в куче. Clone, wake, wake_by_ref и drop не выделяют и не освобождают память; устаревшие токены не могут разбудить новый slot owner. Перед poll ready-бит снимается; после Ready слот аннулируется до уничтожения Future и Waker, включая случай self-wake на завершении. На один single-core runtime общий предел 100 слотов; поколение не оборачивается, регистрация отказывается при исчерпании. Проверка сна под запретом прерываний обращается только к готовности своих живых задач, затем enable_and_hlt (или enable). При poll/await не удерживается глобальная блокировка; очередь скан-кодов и его register/recheck не изменены.

### GREEN

Новый `CARGO_TARGET_DIR=target/os-54-rust-a1`. Пройден полный блок [README](../../../README.md#проверка-в-изолированных-вм) в обоих профилях с `-snapshot -nic none`; исходные 99 тестов сохранены, добавлены 4, всего 103 в каждом профиле, имена между профилями совпали. Хеш рассчитан до следующей сборки.

| Профиль | Код check / test / bootimage | Успешные тесты | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0 / 0 / 0 | 103 | 927744 | `DF8EE634A6061A4129EFD716E701C83D2BCE89A215148564F70F8A44EF99E70D` |
| qemu-power | 0 / 0 / 0 | 103 | 931328 | `BB2A98846B0A20A60EC05E28F69D93DCACF2EFB6906DE2C62241C6EEB3FD1E0C` |

Новые тесты:
- `blog_os::task::executor::tests::duplicate_id_and_executor_drop_do_not_lose_or_reactivate_tasks`
- `blog_os::task::executor::tests::full_queue_refusal_completed_self_wake_and_stale_slot_reuse`
- `blog_os::task::executor::tests::repeated_wakes_schedule_one_poll`
- `blog_os::task::executor::tests::self_wake_does_not_starve_other_task_or_extend_pass`

Проверены 1000 wake → 1 ready → 1 poll, повторная активизация, self-wake и fairness на четырёх проходах, все 100 слотов и отказ 101-й задаче, 100 готовых уведомлений после второго wake, self-wake последнего poll завершённой задачи, старый Waker до/после reuse, consuming wake, отказ дубликату ID и аннулирование после drop Executor. Остальные активные Future получают ровно по одному poll на проход. Не было panic или лишнего poll на тестовых сценариях. Логи обоих профилей и `results.json` в `../runtime-checks/os-54-rust-a1/`. Код `git diff --check` — 0. Nightly предупреждает о переименовании `AtomicU64::fetch_update` в `try_update` (совместимый метод сохранён), прежних lifetime и future-incompat предупреждениях; код возврата не затронут.

### PS/2 и VGA

Загружен новый образ qemu-power из указанного target в QEMU PC/TCG при 128 и 256 МиБ с `-snapshot -nic none`, оба запуска завершились 0. Клавиши поданы QMP send-key с удержанием 16 мс и паузой 55 мс между нажатиями. В каждой ВМ последовательно проверены ровно 12 команд `echo wake1`–`echo wake12`: все ответы совпали; Left + b вставил символ в середину `echo ac` → `abc`, Backspace из `echo badx` → `bad`. Help — 26 имён. Меню из трёх приложений сохранилось; Calculator 6*7 → 42; через Esc из Terminal/Calculator сохранился `wake.txt` = `Test54`. Mem: 128 МиБ → 2 региона, 126345216 байт, 120 МиБ; 256 МиБ → 2 региона, 260562944 байт, 248 МиБ. Логи: `../runtime-checks/os-54-rust-a1/gui-128.log`, `gui-256.log`. Все 6 прежних `demo/*.bin` сверены с хешами OS-53 и неизменны. Проверка ввода ограничена наблюдаемым темпом PS/2; бесконечный аппаратный поток скан-кодов и многопроцессорный режим не заявляются.

### Независимая приёмка OS-54

Review выполнил полный блок в свежем `target/OS-54-Review-a1`: 103 [ok] в каждом профиле, 99 прежних и 4 новых теста Executor, все шесть кодов check/test/bootimage = 0, SHA и размеры совпали с таблицей, 12 тестовых QEMU запущены с `-snapshot -nic none`. На собственной сборке qemu-power проверены 12 из 12 групп PS/2/VGA при 128 и снова 12 из 12 при 256 МиБ, обе QEMU exit 0. Три быстрые строки с повторами поданы с удержанием 10 мс и интервалом 25 мс: повторы не потеряны; echo abc после редактирования, help 26, mem 120/248 МиБ, 7*8=56, файл с текстом verify54 после Esc и dir 1 файл/8 байт сохранились. Первая GUI-попытка сняла кадр до обработки Enter у write; полные повторы с ожиданием ответа прошли. Сохранены шесть исходных demo SHA256. Логи: `../runtime-checks/OS-54-Review-a1/build.log`, `guest-128-a1.txt` (неполный кадр), `guest-128-a2.txt` и `guest-256-a2.txt` (PASS). Review: PASS. Lead подтвердил корректность границ и механизмов, Coordinator разрешил завершение карточки.


## OS-55

Основа: `a63bd428e816fb9534f0755724a6ebf91e9e9693`; ветка `feature/os-55-task-stats`. В пределах карточки изменены src/task/mod.rs, src/task/executor.rs, src/task/stats.rs и src/main.rs. Задача ввода в main теперь именована `desktop`; других живых задач, команд или экранов в этой версии не добавлено.

### RED до реализации

В отдельном `target/os-55-rust-red-a1` сначала написаны два настоящих теста будущего снимка и вызван `cargo --config ... test --offline --locked --lib` в default и qemu-power. Оба cargo exit 101: E0432 (отсутствует crate::task::stats), E0599 (отсутствует Task::named). Гостевая VM не достигалась: RED — недоступность требуемого интерфейса при компиляции, не результат фиктивного runtime. Внешние логи: `../runtime-checks/os-55-rust-red-a1/default-red-test.log`, `qemu-power-red-test.log`, `results.json`.

### Состояние и снимок

`Task::new(future)` совместим со старым вызовом и делегирует `Task::named("task", future)`; статическое имя не служит идентификатором. ID берётся из TaskId, считывается через as_u64. Registry — фиксированный массив из 100 Option<LiveTask>, адресация тем же индексом WakeToken OS-54, метаданные включают точный токен поколения. Регистрация после успешного резерва не изменяет существующие записи; отказ не создаёт строку. Перед каждым реальным Future::poll под короткой блокировкой увеличивается polls (насищение на u64::MAX) и отмечается Running, guard снят до poll. При Pending Running снимается, Ready вычисляется непосредственно по атомарному ready-биту (не cached), иначе Waiting. Во время poll Running имеет приоритет даже после self-wake. На завершении или Drop запись удаляется до аннулирования токена/освобождения Future; stale Waker не переносит метаданные.

`TaskSnapshot` — копия полей id (TaskId/u64), name (&'static str), state (Ready/Running/Waiting) и polls (u64). `TaskSnapshots` хранит ровно `[Option<TaskSnapshot>; 100]`: это ограниченный массив, не Vec/динамическая аллокация. Снимок коротко копирует все 100 слотов под Mutex и отключёнными прерываниями для согласованного ready-наблюдения на одном ядре. Ни guard, ни маска прерываний не остаются у читателя. IRQ0/IRQ1 не обращаются к registry; RawWaker сохраняет CAS из OS-54 без аллокации/освобождения/статистических блокировок. Чтение снимка не меняет статистику, не будит Future; сохранённая копия остаётся неизменной после дальнейших событий. Отдельный высоководный расход стека не измерялся; bounded layout и чтение из тестовых Future подтверждены. До OS-59/60 снимок не выводится пользователю.

### GREEN

Новый `CARGO_TARGET_DIR=target/os-55-rust-a1`; полный блок [README](../../../README.md#проверка-в-изолированных-вм) в обоих профилях, QEMU `-snapshot -nic none`. 103 прежних теста сохранены, добавлены 2, наблюдаемые наборы имён обоих профилей совпали, SHA зафиксированы до следующей сборки.

| Профиль | Код check / test / bootimage | Успешные тесты | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0 / 0 / 0 | 105 | 937472 | `DD48CBA5C11C9B653C355BA35AFC410E217ED8A854CAA44287AC35E5EA482F5B` |
| qemu-power | 0 / 0 / 0 | 105 | 940544 | `66879805C2FF2713189C68FE43137771A57CFFF9E8F6FDF22D3EE3467677DF74` |

Новые тесты:
- `blog_os::task::executor::stat_tests::named_tasks_report_actual_poll_state_and_immutable_snapshots`
- `blog_os::task::executor::stat_tests::snapshot_capacity_and_rejected_tasks_match_live_slots`

Первый тест проверяет два одинаковых имени с разными ID, Ready/0 сразу после spawn, Running/1 внутри реального poll, Waiting/1 после Pending, внешнее wake Ready/1 без роста, self-wake внутри второго poll (Running/2) и Ready/2 после возврата, затем завершение с self-wake и исчезновение строки. Счётчик сверяется с известными тремя poll первой и одним poll второй Future; снимки до/после и повторные чтения не меняют показатели, reuse и stale Waker не активируют нового владельца слота. Второй тест проверяет 100 записей (все ID уникальны), отказ 101-й и другого Executor без публикации метаданных, переход всех строк в Waiting/1, неизменность старой копии и удаление записей после Drop. Оба непосредственно проверены в гостевом тестовом ядре. Внешние профильные логи и results.json в `../runtime-checks/os-55-rust-a1/`; git diff --check exit 0. Прежние предупреждения nightly сохранены, новой ошибки не обнаружено.

### PS/2 и VGA

Новый qemu-power образ (хеш из таблицы) запущен QEMU PC/TCG с 128 и 256 МиБ, `-snapshot -nic none`. Оба exit 0. В каждой VM 12/12 команд echo stats1–12, Left+b вставляет b (`echo ac` → `abc`), Backspace исправляет `echo badx` → `bad`; help по-прежнему 26, меню по-прежнему 3 приложения, Calculator 6*7 → 42, после Esc и возврата в Terminal `stats.txt` = `Test55` сохранился. Mem при 128 МиБ: 2 региона, 126337024 байт, 120 МиБ; при 256 МиБ: 2 региона, 260554752 байт, 248 МиБ. PS/2 hold 16 мс, интервал 55 мс. Логи `../runtime-checks/os-55-rust-a1/gui-128.log`, `gui-256.log`. Снимок проверен внутри гостевых тестовых Future, визуальной реализации статистики пока нет. Все шесть исходных demo SHA256 повторно совпали.

### Независимая приёмка OS-55

Review в отдельном свежем `target/OS-55-Review-a1` выполнил 105 [ok] в каждом профиле, 103 прежних и 2 новых теста stats; все check/test/bootimage exit 0, SHA и размеры совпали с таблицей, по 6 тестовых QEMU в каждом профиле с `-snapshot -nic none`. На собственной qemu-power сборке PS/2/VGA 12/12 при 128 и 12/12 при 256 МиБ, обе ВМ exit 0: три быстрые строки 10 мс hold + 25 мс interval без потери повторов, echo abc после редактирования, help 26, меню 3, mem 120/248 МиБ, Calculator 7*8=56, файл verify55 после Esc сохранён, dir 1 файл/8 байт. При первой 256 МиБ попытке зафиксировано 9 PASS, но кадр калькулятора снят до результата Enter; повтор с ожиданием ответа прошёл 12/12. Логи `../runtime-checks/OS-55-Review-a1/build.log`, `guest-128-a1.txt`, `guest-256-a2.txt` (PASS), `guest-256-a1.txt` (неполный). Независимо сверены шесть исходных demo SHA256, все совпали. Review: PASS. Lead подтвердил корректность границ, алгоритма и протокола; Coordinator разрешил завершение карточки.


## OS-56

Основа: `237e1adf31334d90890772db144628c65eb6dfaa`; ветка `feature/os-56-timer-wait`. Добавлен src/task/timer.rs, изменены src/task/mod.rs, src/task/executor.rs, src/uptime.rs. IRQ0 в src/interrupts.rs не изменён: только increment существующего TickCounter и EOI. В этой карточке ещё нет дополнительной задачи clock, RTC/GUI и команд.

### RED до реализации

В отдельном `target/os-56-rust-red-a1` написаны пять новых тестов timer_tests и выполнен `cargo --config ... test --offline --locked --lib` в default и qemu-power. Оба cargo exit 101 с E0432 (crate::task::timer отсутствует). Это проверка отсутствующего API до реализации без фиктивной заглушки; QEMU не стартовала на RED. Логи `../runtime-checks/os-56-rust-red-a1/default-red-test.log`, `qemu-power-red-test.log`, `results.json`.

### Ожидание срока

Используется текущий атомарный счётчик IRQ0 через interrupts::ticks. Из uptime взята частота PIT 1193182/65536: целая задержка примерно на секунду округлена вверх, `TICKS_PER_SECOND=19` (расчётно около 1,04 с). Абсолютный deadline сравнивается по `now.wrapping_sub(deadline) < 2^63`; допустимый горизонт строго меньше половины диапазона u64, включая переход через u64::MAX. Один Timer хранит максимум одну регистрацию {owner, deadline, Waker}, owner уникален для Future и не переиспользуется при исчерпании ID. Второй Pending waiter получает явный WaitError::Busy, не затирая первого; повторный poll того же owner при изменении Waker заменяет его. Готовность и Drop отменяют только свою запись, поэтому stale cancellation не снимает новую. При уже наступившем сроке Future возвращает Ready, не занимая слот.

Первичная проверка срока происходит до регистрации, вторая после; тик в промежутке разрешает срок в том же poll (без лишнего wake), более поздний тик увидит следующий service или idle recheck. Executor в начале каждого bounded pass берёт наступившую регистрацию, отпускает Mutex, затем вызывает consuming wake ровно один раз вне IRQ. Таймерная Future в ожидании не poll-ится на каждом тике. Перед сном Executor отключает IRQ, повторно проверяет готовые задачи и срок; если срок уже наступил, включает IRQ и возвращается к service, иначе enable_and_hlt (без guard). IRQ0 не обращается к RTC/VGA/heap/очереди задач; ни timer guard, ни IRQ mask не удерживаются через Future::poll/await, clone/drop/wake Waker не под registry lock.

### GREEN

Новый `CARGO_TARGET_DIR=target/os-56-rust-a1`; полный блок [README](../../../README.md#проверка-в-изолированных-вм) в обоих профилях, QEMU `-snapshot -nic none`. 105 прежних +5 новых тестов, одинаковые наборы имён, хеши сняты до следующей сборки.

| Профиль | Код check / test / bootimage | Успешные тесты | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0 / 0 / 0 | 110 | 941056 | `31B5A6AE7354007993410AC4393C3B8182972E21954B4D2C8F122E425273319C` |
| qemu-power | 0 / 0 / 0 | 110 | 944128 | `DE207A78C89BDFA76BC6EF32AFCDB946CCCE7811AD33041B0C86C20706A665CF` |

Новые тесты:
- `blog_os::task::executor::timer_tests::deadline_crossing_between_check_and_registration_resolves_same_poll`
- `blog_os::task::executor::timer_tests::fake_deadline_re_register_and_service_only_once`
- `blog_os::task::executor::timer_tests::fake_ticks_do_not_poll_waiting_executor_task`
- `blog_os::task::executor::timer_tests::fake_wrap_busy_cancel_and_stale_owner`
- `blog_os::task::executor::timer_tests::real_irq_ticks_wake_executor_after_hlt_without_polling_each_tick`

Проверены fake tick 100→103 (до срока 0 wake, на сроке ровно 1 и после 0 новых; latest Waker после повторной регистрации), Ready при входе на сроке и после, wrap MAX-1/MAX/0→1, Busy второго, старый owner после освобождения, Drop/cancel и повторная регистрация, wake строго один при service после срока. Подставной read пересекает deadline между первой проверкой и регистрацией: второй read завершает тот же poll, 0 дополнительных wake и 0 оставшихся регистраций. В тесте fake Executor после стартового poll (Waiting/1) четыре тика before deadline не увеличили polls, на сроке ровно один wake и второй poll с Running/2, завершившаяся запись исчезла, соседняя Future имела 1 poll. Реальный гостевой IRQ0/Executor тест ждал 19 тиков с sleep_if_idle (assert минимум один переход тика при сне); до завершения фактический polls=1, после await внутри Future Running/2 и deadline достигнут, соседняя задача poll=1, повторный service не будит завершённую задачу. Все эти проверки [ok] в обоих профилях. Тест не измерял системные миллисекунды и энергопотребление. Внешние логи и results.json в `../runtime-checks/os-56-rust-a1/`; git diff --check exit 0. Прежние предупреждения nightly сохранены.

### PS/2 и VGA

Новый qemu-power образ (хеш из таблицы) запущен QEMU PC/TCG при 128 и 256 МиБ с `-snapshot -nic none`; оба exit 0. В каждой VM 12/12 команд echo timer1–12, Left+b вставил b (`echo ac` → `abc`), Backspace исправил `echo badx` → `bad`; help по-прежнему 26, меню по-прежнему 3 приложения, Calculator 6*7 → 42, после Esc и возврата в Terminal `timer.txt` = `Test56` сохранён. Mem при 128 МиБ: 2 региона, 126328832 байт, 120 МиБ; при 256 МиБ: 2 региона, 260546560 байт, 248 МиБ. PS/2 hold 16 мс, интервал 55 мс. Логи `../runtime-checks/os-56-rust-a1/gui-128.log`, `gui-256.log`. В штатной сборке новая задача часов ещё не запускается: работа timer Future с реальным IRQ проверена гостевым тестовым ядром отдельно. Все шесть исходных demo SHA256 повторно совпали.

### Независимая приёмка OS-56

Review в отдельном свежем `target/OS-56-Review-a1` подтвердил 110 [ok] в каждом профиле, 105 прежних и 5 timer tests; все check/test/bootimage exit 0, те же SHA/размеры, по шесть тестовых QEMU с `-snapshot -nic none`. Реальный IRQ0/HLT deadline 19 ticks, рост tick после сна, до срока polls=1, после Future Running/2, сосед poll=1, повторный service без wake; fake deadline, re-register/once, Busy/cancel/reuse/stale owner, wrap и race прошли. На собственной qemu-power PS/2/VGA 12/12 при 128 и 12/12 при 256 МиБ в первой попытке, обе ВМ exit 0: три быстрые строки 10 мс hold + 25 мс interval, echo abc после редактирования, help 26, меню 3, mem 120/248 МиБ, Calculator 7*8=56, verify56 после Esc сохранён, dir 1 файл/8 байт. Логи `../runtime-checks/OS-56-Review-a1/build.log`, `guest-128-a1.txt`, `guest-256-a1.txt`. Сохранены шесть исходных demo SHA256. Проверен single-core, 19 ticks расчётно около 1,04 с, half-range deadline; физические миллисекунды/энергопотребление отдельно не измерены, clock и UI не введены. Review: PASS. Lead подтвердил технические границы и протокол; Coordinator разрешил завершение карточки.


## OS-57

Основа: `96da3639f1147e9b8f8db2575863b6b164694dbd`; ветка `feature/os-57-clock-task`. Изменены четыре разрешённых исходных пути src/main.rs, src/task/mod.rs, src/task/clock.rs, src/task/keyboard.rs. Прежний bounded RTC-источник src/rtc.rs, IRQ0/IRQ1 и исполнитель не изменены; визуальных часов на этом этапе ещё нет.

### RED до реализации

В отдельном `target/os-57-rust-red-a1` сначала написаны три теста clock/budget, затем `cargo --config ... test --offline --locked --lib` в обоих профилях. Оба cargo exit 101 с E0432 (clock API отсутствует) и E0425 (poll_scancode_batch/SCANCODE_BUDGET отсутствуют). QEMU не стартовала на RED: подтверждено отсутствие интерфейсов, не фиктивное поведение. Логи `../runtime-checks/os-57-rust-red-a1/default-red-test.log`, `qemu-power-red-test.log`, `results.json`.

### Фоновая работа

После heap init в main регистрируются две настоящие Future на существующем Executor: именованные desktop и clock. Clock немедленно читает прежний bounded RTC, публикует latest и следующий срок от свежего tick после чтения/публикации (19 PIT ticks, расчётно около 1,04 с). При опоздании на несколько периодов производится одно чтение, нет catch-up burst; неожиданный отказ timer завершает clock вместо busy loop/паники (clock единственный штатный waiter). RTC failure публикует `--:--:--`, следующий sample заменяет ошибку. ClockSnapshot содержит 8 ASCII-байт HH:MM:SS/placeholder и sequence, увеличивающийся на каждое реальное чтение, даже None и повтор значения; хранится только один актуальный снимок. Копия согласована под коротким Mutex, consuming AtomicWaker уведомляет одну ожидающую desktop Future после освобождения guard. Check latest sequence → register → recheck покрывает гонку и не теряет последнее обновление; несколько публикаций до poll объединяются. Desktop в одном poll_fn принимает clock updates как модель и повторно регистрирует Waker; отдельно обрабатывает до 16 raw scancode за фактический poll с Pending+selfwake при исчерпании бюджета. Декодер, меню, Terminal и RAMFS остаются у desktop, каждый scancode передаётся по прежнему маршруту. Ни clock, ни прерывания не рисуют VGA; отображение времени отложено до OS-58.

### GREEN

Новый `CARGO_TARGET_DIR=target/os-57-rust-a1`, полный блок [README](../../../README.md#проверка-в-изолированных-вм) в обоих профилях, каждый QEMU `-snapshot -nic none`. 110 прежних +3 новых теста, имена совпали между профилями; SHA сняты до следующей сборки.

| Профиль | Код check / test / bootimage | Успешные тесты | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0 / 0 / 0 | 113 | 955904 | `80E985E4DD20A7E6E71FFEA6BA0CDEFC9282EDAA97E5177CB0D7FD5FCC210599` |
| qemu-power | 0 / 0 / 0 | 113 | 959488 | `43AE37FC41CB7AC893A7A16316496B75D067B9ED879F8FD423D420CA3B05B771` |

Новые тесты:
- `blog_os::task::clock_tests::fake_rtc_initial_tick_error_recovery_and_skip_late_periods`
- `blog_os::task::clock_tests::latest_clock_signal_coalesces_and_registration_rechecks`
- `blog_os::task::keyboard::budget_tests::scancode_budget_bounds_one_poll_and_preserves_order`

Fake RTC: initial 12:34:56, следующий 12:34:57, None → --:--:--, восстановление 12:34:59, задержка пяти периодов → одно чтение 13:00:03, повтор того же RTC значения повышает sequence лишь на один. Проверены fresh deadline после задержки чтения и wrap. Fake notify: три публикации до потребления → один wake, latest sequence3, неизменная старая копия; re-arm/latest, имитация публикации между первой проверкой и register → Ready через recheck, последующая публикация будит свежую регистрацию. Тест бюджета: 33 synthetic raw bytes за три фактических вызова функции 16/16/1, ровно два self-wake, порядок сохранён; независимые PS/2 проверки ниже используют реальный ввод. Все [ok] в обоих гостевых тестовых профилях. Логи и results.json в `../runtime-checks/os-57-rust-a1/`; git diff --check exit 0. Прежние предупреждения nightly сохранены.

### Реальная штатная работа без клавиш

Проверен новый qemu-power образ в QEMU PC/TCG, `-snapshot -nic none` при 128 и 256 МиБ. Без введения диагностики в ядро: внешний скрипт `../runtime-checks/os-57-rust-a1/observe57.py` определил адреса по существующему ELF через portable llvm-nm (CLOCK 0x26d3b8, TIMER_TICKS 0x26e9d8, REGISTRY 0x26d3e8, размер registry 4808), QMP virtual-memory read наблюдал sequence/value, IRQ0 ticks и реальные живые TaskId/name/polls по занятому slot. ClockBus repr(C) начинается с AtomicU64 sequence; registry на данной сборке имеет 8-байтный заголовок Mutex и 100 слотов по 48 байт (name pointer/length, WakeToken, id, polls, flag), имена считываются по фактическим указателям, а остальные слоты отсутствуют. Это наблюдение разметки конкретной сборки и проверенной версии компилятора, не обещание стабильного Rust ABI. Снимки после первой публикации (sequence=1) и через ~10 секунд host monotonic; в промежутке ни одного send-key. Обе VM имели ровно desktop (ID 0) и clock (ID 1). Указанное время — наблюдённое RTC гостя, не локальная временная зона пользователя.

| ОЗУ, МиБ | Host секунд | IRQ0 ticks | Sequence | RTC guest | clock ID: polls | desktop ID: polls |
|---:|---:|---|---|---|---|---|
| 128 | 10.016 | 3→186 (+183) | 1→10 (+9) | 22:58:10→22:58:19 | 1: 1→10 | 0: 2→11 |
| 256 | 10.0385 | 2→184 (+182) | 1→10 (+9) | 22:58:35→22:58:44 | 1: 1→10 | 0: 2→11 |

Обе VM дали ровно 9 новых обновлений за измеренный интервал, обе Future остались живыми, polls clock и desktop выросли на 9; это фактическая работа фоновой Future без постоянного самопробуждения. Сравнены все 2000 слов VGA до/после, полное совпадение (SHA256 `CC7C65D9C69147B3939962C96A0CEF0AD5618F5E567B57449BACF621FEF82B1B`); фон не менял screen. Наблюдения host/PIT не являются измерением физического энергопотребления или универсальной точности PIT.

Затем в каждой VM реальный PS/2 hold 16 мс, интервал 55 мс: 12/12 echo clock1–12, Left+b вставил b (`echo ac` → `abc`), Backspace исправил `echo badx` → `bad`; help по-прежнему 26, меню по-прежнему 3 приложения, Calculator 6*7 → 42, после Esc и возврата в Terminal `clock.txt` = `Test57` сохранён. Mem при 128 МиБ: 2 региона, 126316544 байт, 120 МиБ; при 256 МиБ: 2 региона, 260534272 байт, 248 МиБ. Обе QEMU exit 0. Полные логи с ELF/snapshot/tick/poll/VGA и PS/2: `../runtime-checks/os-57-rust-a1/gui-128.log`, `gui-256.log`. Все шесть исходных demo SHA256 повторно совпали.


Независимая приёмка: **Lead ОДОБРЕНО; Review PASS (113+113, 13/13+13/13)**. Отдельный target `OS-57-Review-a1`: все шесть команд exit 0, по 113 фактических [ok] в профиле (110 прежних +3), размеры и SHA256 совпали со сборками Rust. Review самостоятельно прочитал символы production ELF (`llvm-nm` + проверка layout по `llvm-objdump`): CLOCK 0x26d3b8, TIMER_TICKS 0x26e9d8, REGISTRY 0x26d3e8 (4808 B, запись 48 B, polls +0x20, running +0x28); через QMP только чтение памяти и VGA. Это разметка именно этой компиляции, не стабильный ABI Rust.

| Память | Host monotonic | PIT ticks | sequence | RTC |
|---|---:|---|---|---|
| 128 МиБ | 10.0625 s | 3→185 (+182) | 1→10 (+9) | 23:01:19→23:01:28 |
| 256 МиБ | 10.008 s | 3→185 (+182) | 1→10 (+9) | 23:01:45→23:01:54 |

Обе ВМ: реальные desktop ID0 polls 2→11 и clock ID1 polls 1→10, ID/token стабильны, 0 клавиш на протяжении наблюдения. Все 2000 слов VGA совпали побайтно (SHA256 CC7C65D9C69147B3939962C96A0CEF0AD5618F5E567B57449BACF621FEF82B1B). Далее три быстрые строки повторяющихся символов (10 ms hold +25 ms interval), echo abc после правки, help 26/menu 3, mem 126316544/260534272 B = 120/248 MiB, 7*8=56, файл verify57 и dir 1/8 сохранились после Esc. Обе QEMU exit 0. Первичная 128 МиБ попытка: idle PASS (+9 за 10.016 s), ранний снимок до вывода echo; повтор с ожиданием точной строки успешно завершил оба сценария. Логи `../runtime-checks/OS-57-Review-a1/build.log`, `guest-128-a1.txt` (неполный), `guest-128-a2.txt`, `guest-256-a2.txt`, самостоятельный `observe57-review-a2.py`. Шесть прежних образов сохранили SHA256. Часы в VGA ещё не добавлены; guest RTC не гарантирует локальное время, single-core и квантование PIT, физическая точность/энергопотребление отдельно не измерены.


## OS-58

Основа: `cb8ea8bda271e5ae1efc1db20e4864ee2bc21753`; ветка `feature/os-58-live-clock`. Изменены три разрешённых исходных пути src/desktop.rs, src/task/keyboard.rs, src/vga_buffer.rs (в последнем только проверка). Прежний RTC, Executor, IRQ0/IRQ1, shell, Calculator, RAMFS и команды не изменены.

### RED до реализации

В отдельном `target/os-58-rust-red-a1` написаны три теста: полный VGA из 2000 u16 (символ и атрибут), Terminal model-only с полным снимком/состоянием Writer и одновременно готовые ClockBus/Set1-байты. Затем `cargo --config ... test --offline --locked --lib` в обоих профилях. Оба cargo exit 101 с E0599 (нет Desktop::update_clock) и E0425 (нет poll_desktop_events); QEMU на RED не запустилась из-за отсутствующих интерфейсов. Логи `../runtime-checks/os-58-rust-red-a1/default-red-test.log`, `qemu-power-red-test.log`, `results.json`.

### Отображение

Desktop хранит последний clock_text из 8 ASCII-байт (начальный `--:--:--`). Единый draw_clock использует Frame::cell для строки 0, столбцов 56–63 включительно, attr 0x70. Он вызывается и в общем полном заголовке при входе/возврате в Menu, Calculator, System Info, и отдельно из update_clock при изменении текста. Равный текст не рисуется повторно, sequence всё равно принимается. В Terminal обновляется только clock_text, ни единого VGA/Writer-вызова; консольный курсор, цвет, история и команда принадлежат прежним Shell/Writer. Начальный snapshot прочитан до render_menu. В одном poll_fn функция poll_desktop_events принимает latest и повторно регистрирует clock Waker (при второй Ready selfwake), затем обрабатывает прежний ограниченный batch до 16 raw scancode в том же poll; не держит lock через Future::poll/await, нет ожидания/чтения RTC в desktop. System Info sample_ticks по-прежнему меняется только при входе/R, Calculator сохраняет состояние. Clock Future и прерывания не получили права писать VGA.

### GREEN

Новый `CARGO_TARGET_DIR=target/os-58-rust-a1`, полный блок [README](../../../README.md#проверка-в-изолированных-вм) в двух профилях, каждый QEMU `-snapshot -nic none`.

| Профиль | Код check / test / bootimage | Успешные тесты | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0 / 0 / 0 | 116 | 959488 | `1423E834D3EA1A2F421FA7563B629B3B59390771371B9BFA28A529335B94655F` |
| qemu-power | 0 / 0 / 0 | 116 | 963072 | `DC3116EC7E6B30A593E02AAA2CF91F00EEA42EA66A6391C6F65C4C0464AC1BC2` |

Сравнены имена [ok] с сохранённым OS-57 results.json: оба профиля сохранили все 113 прежних тестов, ровно 3 новых, ни одного пропущенного, одинаковые 116 уникальных имён. Старый full menu test изменил ожидаемые только 8 ячеек заголовка (пусто → --:--:--); остальные 1992 слова для всех трёх выборов и все проверки атрибутов сохранены. Новые тесты:
- `blog_os::desktop::tests::clock_patch_preserves_all_other_vga_cells_and_window_state`: Menu --:--:-- → 12:34:56 → 23:45:07; Calculator 23:45:07 → 12:34:56 при выражении 12+3; System Info 12:34:56 → --:--:-- → 00:00:01, sample_ticks неизменен. Сравнение всех 2000 слов на каждом шаге, только индекс 56–63 может отличаться, все восемь проверены с attr 0x70, повтор того же текста оставляет все слова прежними; вход/выход рисует последний текст.
- `blog_os::vga_buffer::terminal_clock_update_is_model_only_and_preserves_writer`: Terminal со строкой history entry, draft echo ac, положение Writer 10, attr 0x0a; два различных обновления сохраняют позицию, цвет и все 2000 ScreenChar. Возврат в Menu показывает 23:45:07. История Shell проверена реальным вводом ниже.
- `blog_os::task::keyboard::budget_tests::ready_clock_and_scancode_are_processed_in_one_desktop_poll`: действительный ClockBus и поток Set1 0x02/0x82, декодер и route в той же production-функции poll_desktop_events, одна итерация poll: sequence1, на VGA 12:34:56 attr0x70, Calculator ввёл 1; последующая публикация None пробуждает повторно зарегистрированный Waker один раз. Подставной источник времени/байтов только в тесте.

Все три [ok] в обоих гостевых тестовых профилях, логи `../runtime-checks/os-58-rust-a1/{default,qemu-power}-{check,test,bootimage}.log`, results.json, git diff --check exit 0. Прежние warnings nightly остаются.

### Реальный PS/2/VGA в QEMU

Power-образ из собственной сборки, QEMU PC/TCG, `-snapshot -nic none`. Внешний `observe58.py` читает 2000 u16 VGA через QMP, сохраняет все кадры в `vga-{128,256}-{menu,calc,info,terminal}-{before,after}.bin` по 4000 B и SHA256 в логах. По ELF этой сборки llvm-nm определён CLOCK 0x26d8b8 (48 B), read-only QMP читает sequence/value, сверяет sequence до/после и реальные 8 ASCII-байт с VGA (не стабильный Rust ABI). Никаких изменений гостевого кода ради наблюдения. При входе и на Esc актуальные sequence/text совпали с CLOCK. Между снимками каждого статического экрана не отправлены клавиши; весь VGA сравнён, атрибуты заголовка 0x70, изменились только перечисленные индексы строки 0.

| ОЗУ | Menu | Calculator (введено 12+3) | System Info | Ticks до/после R |
|---|---|---|---|---|
| 128 МиБ | 23:11:02→23:11:03, [63] | 23:11:03→23:11:04, [63] | 23:11:04→23:11:05, [63] | 44→44 без R, затем 59 |
| 256 МиБ | 23:11:38→23:11:39, [63] | 23:11:39→23:11:40, [62,63] | 23:11:40→23:11:41, [63] | 44→44 без R, затем 58 |

В обеих ВМ Calculator выражение 12+3_ осталось в той же позиции, Enter выдал 15. Menu/Calculator/Info sequence на idle шаге росли 1→2, 2→3, 3→4 соответственно. Изменение цвета/соседних слов и полный redraw от часов не наблюдались, вне восьми ячеек полное совпадение. В обеих ВМ Terminal: color 0a, echo first, echo second, history точно эти три команды; draft echo ac (Left перед c), видимая каретка атрибут 0x70 в столбце 10, соседний attr 0x0a. За 10.0 s host monotonic без клавиш CLOCK sequence7→16 (+9) при полном совпадении всех 2000 VGA слов (оба кадра обеих ВМ SHA256 `5D8EDBDA524D39CCD628FF10F5AB005E7158DDE5970B1C3B29FC8A827D4E9093`). Ввод b и Enter без восстановления/перезагрузки дал abc; history после — те же три строки плюс echo abc. Это подтверждает сохранность draft/cursor/color/history, не только пикселей. После 12/12 echo live1–12, исправления Backspace badx→bad, help ровно 26 команд, меню 3 приложения; mem 128: 126308352 B, 2 региона/120 MiB; 256: 260526080 B, 2 региона/248 MiB. touch/write live.txt Test58, Esc: Menu сразу latest seq28/23:11:30 (128) и seq27/23:12:05 (256), при повторном входе type live.txt вернул Test58. Обе QEMU и скрипты exit 0; логи `../runtime-checks/os-58-rust-a1/gui-128.log`, `gui-256.log`. Все 16 бинарных снимков сохранены вне Git.

Шесть прежних demo SHA256 повторно совпали. Ограничения: single-core, 19 PIT ticks на период, наблюдаемое время — RTC конкретного гостя, физические точность/энергопотребление не измерены. Ошибка RTC/placeholder проверены fake test, реальное отключение RTC не моделировалось; ps/Task Manager не добавлены, две штатные задачи сохранены.


### Независимая приёмка OS-58

**Lead ОДОБРЕНО; Review PASS (116+116, 27/27+27/27)**. В отдельном `target/OS-58-Review-a1` выполнены оба полных блока README: 6 exit 0, те же SHA256/размеры, 113 прежних +3 новых [ok], шесть тестовых изолированных QEMU на профиль. Независимый QMP/ELF observer проверил собственные power-образы на 128 и 256 МиБ с первой попытки, оба exit 0. На обоих Menu/Calculator/Info sequence 1→2/2→3/3→4, latest matched CLOCK snapshot.

| Память | Clock Menu → Calc → Info (до/после) | Изменившиеся индексы Menu/Calc/Info | Ticks static → R |
|---|---|---|---|
| 128 МиБ | 23:13:09→10→11→12 | [62,63] / [63] / [63] | 44→44 →58 |
| 256 МиБ | 23:13:40→41→42→43 | [63] / [63] / [63] | 42→42 →59 |

Все остальные VGA слова неизменны, attr0x70; выражение 12+3_ сохранилось, Enter15. Terminal 10 s без клавиш, на обеих ВМ seq8→17; все 2000 u16 одинаковы (SHA256 `5D8EDBDA524D39CCD628FF10F5AB005E7158DDE5970B1C3B29FC8A827D4E9093`), caret col10 attr0x70, соседний attr0x0a. Draft echo ac + Left, затем b→abc и history точно прежние три строки + echo abc. Также три быстрые строки повторяющихся символов (10 ms hold +25 ms interval), Backspace, help26/menu3, mem 126308352/260526080 B=120/248 MiB, RAMFS verify58 сохранился после Esc; Menu сразу latest seq27/28. Реальные desktop ID0/clock ID1 в registry данной сборки: начальные polls 3/2, конечные 602/29 (128) и 604/30 (256); стабильные token и идентификаторы. Логи `../runtime-checks/OS-58-Review-a1/build.log`, `guest-128-a1.txt`, `guest-256-a1.txt`, независимый `observe58-review.py`, 18 raw кадров ×4000 B (включая Info R), сравнены 16 пар. Шесть прежних demo SHA совпали, ограничения сохранены; ошибка RTC проверена тестовым источником. Review и Lead сверили исходники, RED, GREEN, полный VGA и CHECKS; Coordinator разрешил завершение карточки.


## OS-59

Основа: `fa525513136beee3adc4e6208c48e9cfe612e4e0`; ветка `feature/os-59-ps-command`. Изменены три разрешённых источника src/shell.rs, src/shell/commands.rs, src/task/stats.rs. Executor, IRQ, clock, desktop, RAMFS и heap не изменены; Task Manager ещё не добавлен.

### RED до реализации

В отдельном `target/os-59-rust-red-a1` написаны три теста: реальный пустой/одиночный/полный снимок (100 задач) и инвертированный порядок слотов после reuse; max-u64 ID/POLLS, предел имени, все состояния; help/Tab/аргумент с проверкой неизменности registry. Оба `cargo --config ... test --offline --locked --lib` exit 101 с E0425: отсутствуют ps_output и ps_task_line. QEMU RED не запустилась из-за отсутствующих интерфейсов. Логи `../runtime-checks/os-59-rust-red-a1/default-red-test.log`, `qemu-power-red-test.log`, results.json.

### Реализация

Одна запись `ps` в уже существующей metadata GROUPS (системный ряд) используется help/help ps и Tab. Dispatch с пустым аргументом получает один действительный copied `task::stats::snapshot()`. Непустой аргумент даёт строго `Usage: ps` до вызова snapshot, без действий над задачами. После возврата snapshot guard и IRQ mask уже сняты. Только локальная копия сортируется in-place по TaskId (не по номеру слота), unused None пропускаются итератором. Для единой текстовой формы TaskState::as_str возвращает Ready/Running/Waiting. Header ID NAME STATE POLLS, каждая строка 74 колонки (20 для целого u64 ID, 24 printable ASCII для имени, 7 state, 20 для полного u64 polls, три разделителя). Нет обрезания числовых полей; нестандартный label берёт максимум первые 24 символа, не-ASCII/непечатные заменяются ?, без разрыва UTF-8/новой строки и изменений имени или ID в registry. Пустой снимок выводит только header, полный выводит все 100 строк+header через прежний Output::Formatted (обычная прокрутка Terminal), без промежуточного heap-буфера и без блокировки при форматировании. Реальное desktop во время собственного poll может быть Running; clock Ready или Waiting. POLLS — вызовы Future::poll, не PID/процесс/время CPU. Окна не считаются задачами.

### GREEN

Новый `CARGO_TARGET_DIR=target/os-59-rust-a1`, полный блок [README](../../../README.md#проверка-в-изолированных-вм) в обоих профилях, каждый QEMU `-snapshot -nic none`.

| Профиль | Код check / test / bootimage | Успешные тесты | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0 / 0 / 0 | 119 | 1030656 | `B3552323146A353F572D3EC560C531D2FBA08E0A6653791C37448E45DFB977D1` |
| qemu-power | 0 / 0 / 0 | 119 | 1033728 | `EC709B8403D00B0F72A0F7C522F9BE516D2B883D9ED328CC6F650E99210EB1DD` |

Сравнены [ok] имена с OS-58 results.json: все 116 прежних сохранены, ни одного потерянного, 3 новых, оба профиля имеют одинаковые 119 уникальных имён. Из старого теста shell_commands_report_only_supported_commands_and_preserve_arguments изменён лишь ожидаемый системный ряд help, добавлен один ps; тест unique ASCII topic остаётся прежним. Новые:
- `blog_os::shell::tests::ps_formats_empty_single_full_and_reused_slot_actual_snapshots`: header без фиктивной строки на пустом, одиночный действительный Executor task, два разных реальных ID с одинаковым именем (старый слот освобождён, новый ID в меньшем слоте, исходный порядок строго инвертирован), полный 100 distinct TaskId через обратный порядок spawn. Сопоставлены все выводимые поля с копией фактических metadata сортированной отдельно, каждая строка ≤80 колонок; snapshot до/после одинаков, после Drop задач нет.
- `blog_os::shell::tests::ps_row_fits_vga_without_truncating_ids_or_poll_counts`: контролируемые u64::MAX ID и polls полностью 18446744073709551615, все три состояния, длинное имя ограничено 24, ровно 74 колонки; a + newline + Unicode Ж + b → a??b; контрольное значение только тест formatter, не фиктивный runtime.
- `blog_os::shell::tests::ps_is_one_help_topic_completes_and_rejects_argument_without_mutating_tasks`: 27 metadata, help ps две ожидаемые строки, p→ps единственный match, actual witness task, обычные ps и ps extra отдают ожидаемые строки, copied snapshot до/после равен; после Drop пусто.

Все три [ok] в обоих гостевых тестовых профилях. Логи `../runtime-checks/os-59-rust-a1/{default,qemu-power}-{check,test,bootimage}.log`, results.json. Краткий разрыв связи во время сборки: при восстановлении проверены все шесть завершённых логов/result, процессы отсутствовали, повторной сборки не потребовалось. git diff --check exit 0, прежние warnings nightly остаются.

### Реальный ps и регрессия в QEMU

Power-образ собственной сборки, QEMU PC/TCG, `-snapshot -nic none` при 128 и 256 МиБ. Внешний `observe59.py` по ELF этой сборки (llvm-nm) определил REGISTRY 0x276668/4808 B, READY_SLOTS 0x277930/800 B, CLOCK 0x276638/48 B. QMP virtual-memory read: 8 B header, 100 ×48 B rows (name pointer/length, token, ID, polls, flag), два чтения registry для стабильности; проверка соответствия token в 100 atomic ready slots, фактические имена по указателям и state из running/ready. Разметка конкретной компиляции не стабильный ABI Rust, гостевой код для наблюдения не изменён. Перед и после команд фактические idle state Waiting, при выводе desktop Running. Напечатанные счётчики попали между измеренными значениями до и после (ввод клавиш и wake могут увеличить счётчики). В обеих ВМ изначально только desktop ID0/token0x80/polls2 и clock ID1/token0x101/polls1.

| ОЗУ | ps первый desktop / clock | Registry before→after desktop / clock | Host idle | Actual clock polls idle | ps второй desktop / clock | Registry before→after desktop / clock |
|---|---|---|---:|---|---|---|
| 128 МиБ | Running 36 / Waiting 2 | 31→37 / 2→3 | 5.078 s | 3→7 (+4) | Running 46 / Waiting 7 | 41→48 / 7→8 |
| 256 МиБ | Running 36 / Waiting 2 | 31→36 / 2→2 | 5.078 s | 2→7 (+5) | Running 46 / Waiting 7 | 41→47 / 7→8 |

В обеих ВМ ровно три строки таблицы (header + две реальные задачи), все по 74 колонки, increasing ID 0,1. При втором ps clock polls вырос 2→7; ≥5 s без клавиш реально росли polls clock и desktop, все 2000 слов Terminal VGA без изменения (SHA256 `D373E6D569B21B2A6CE2326D222FE58A1B0268C4A7BB391596AE4EBB0B9A68C0`). `ps extra` ответил Usage: ps; те же имена/ID/token, никакой новой задачи. Числа polls могут меняться из-за штатного ввода/таймера, unit test выше отдельно подтвердил точное равенство registry при недопустимом аргументе без polling. Help ровно 27 уникальных имён, help ps — ps и List live tasks and executor poll counts., реальный PS/2 p + Tab завершил ps.

Обе ВМ: color 0a, echo first, draft echo ac + Left, все 2000 u16 VGA за 10.016 s совпали, marker col10 attr0x70 и соседний attr0x0a, затем b и Enter дали abc. History точно help, help ps, ps, ps, ps extra, color 0a, echo first, echo abc. 12/12 echo pslive1–12, Backspace badx→bad. Menu 3 приложения, часы менялись только в индексе 63 и совпадали с CLOCK; Calculator незавершённое 7*8 не изменилось при обновлении времени (полное сравнение VGA, только индекс63), Enter→56. После Calculator/menu вернулись в Terminal, те же две задачи/ID/token; mem 128: 126242816 B/2 regions/120 MiB; 256: 260460544 B/2 regions/248 MiB. RAMFS touch/write ps.txt Test59, после Esc и возврата type Test59, dir 1 файл/6 байт. Финальные actual registry polls desktop636/clock34 (128) и 635/33 (256), обе Waiting, те же ID/token. Обе VM/scripts exit 0 с первой попытки, GUI128 завершилась в фоне при кратком разрыве связи, полный лог/exit получены после восстановления. Логи `../runtime-checks/os-59-rust-a1/gui-128.log`, `gui-256.log`, `observe59.py`; все 6 старых demo SHA256 повторно совпали.

Ограничения: single-core, 100 bounded live tasks; это наблюдение вызовов Future::poll, не доля времени CPU и не PID. Физическое время/энергопотребление не измерены, Task Manager и новые процессы/потоки не введены.


### Независимая приёмка OS-59

**Lead ОДОБРЕНО; Review PASS (119+119, 22/22+22/22)**. Отдельный свежий target `OS-59-Review-a1`, оба полных блока README: 116 прежних +3 новых [ok], 6 exit 0, те же SHA256/размеры, по шесть изолированных тестовых QEMU на профиль. Независимый QMP/ELF observer на собственной power-сборке, 128/256 МиБ с первой попытки, оба exit 0. В каждой ВМ первый ps: desktop ID0 Running 37, clock ID1 Waiting 3 (registry до/после desktop36→38, clock3→3), второй ps: desktop Running48, clock Waiting8 (registry desktop43→49, clock8→8). За 5.047 s (128) и 5.063 s (256) без клавиш actual clock polls3→8, все 2000 u16 VGA одинаковы. Ровно 74 колонки каждой строки по возрастанию ID 0,1. ps extra Usage: ps, stable token0x80/0x101, новых задач нет (unit test с exact immutable snapshot), help ровно 27 уникальных имён, help ps две строки, реальный p + Tab → ps.

Menu 3, изменение CLOCK только индекс63; Terminal color0a/caret/draft сохраняются при 2 s idle, insert abc/Backspace badx→bad, Calculator42 и clock-only patch; RAMFS verify59 и dir 1 файл/8 B после Esc. Mem 126242816/260460544 B =120/248 MiB. Финальный registry ровно те же две задачи/ID/token, polls desktop295/clock20 (128), desktop296/clock21 (256), обе Waiting. Логи `../runtime-checks/OS-59-Review-a1/build.log`, `guest-128-a1.txt`, `guest-256-a1.txt`, самостоятельный `observe59-review.py` и raw VGA. Шесть прежних demo SHA совпали. Review и Lead сверили исходники, RED, GREEN и CHECKS; no guest instrumentation, single-core/100 bounded tasks, нет CPU%/PID окон/Task Manager. Coordinator разрешил завершение карточки.


## OS-60

Основа: `378d872c6434bef60795c7ceff63ac1cba44a39f`; ветка `feature/os-60-task-manager`. Изменены два разрешённых исходных пути src/desktop.rs и src/task/keyboard.rs; task/stats.rs используется без изменений (snapshot/sort_by_id/TaskState::as_str из прежних карточек). Нет новых команд, задач, операций остановки, изменений IRQ, RTC, Executor, RAMFS или heap.

### RED до реализации

В отдельном `target/os-60-rust-red-a1` написаны 4 теста: четыре пункта меню/20 входов и возвращений, реальный sorted snapshot и очистка строк при сокращении, max-u64/длинное имя/край строки, одновременное получение clock и PS/2/R/Esc без stale redraw. Оба fresh `cargo --config ... test --offline --locked --lib` exit 101: E0599 отсутствуют Screen::TaskManager/render_task_manager/refresh_task_manager и E0425 draw_task_row. QEMU RED не запустилась из-за отсутствующих интерфейсов. Логи `../runtime-checks/os-60-rust-red-a1/default-red-test.log`, `qemu-power-red-test.log`, results.json.

### Реализация

Task Manager — четвёртая APPS (строка 14, после System Info); остальные три позиции, рамка/цвета, выделение и навигация сохранены, Up/Down циклические, Esc возвращается к выбранному пункту. Entry строит один общий Frame (palette face 0x70, cyan footer 0x30, обычная тень) с верхними часами и окном x=1..78, y=4..20. Таблица ID NAME STATE POLLS, 74 колонки x=3..76, header y=6, до 10 строк y=8..17, y=19 Showing N of total, поэтому ограничение при большем количестве явное, за рамку ничего не выводится. ID/polls — полные u64 (20 цифр), label ≤24 printable ASCII символов (непечатные/не-ASCII → ? без изменения имени в registry), state ≤7, без PID/CPU/kill/process metrics. Для входа, R/r и каждого нового clock sequence (даже при неизменном RTC тексте) берётся ровно одна owned копия того же task::stats::snapshot(), что ps, сортируется по TaskId до Frame lock/IRQ mask; прежняя таблица и хвосты строк/счётчика очищаются, рисуется ограниченный префикс. В Task Manager обновление касается только восьми клеток часов и строк/счётчика; полная рамка при входе, R только в активном окне. Guard screen==TaskManager препятствует старому redraw после Esc. На остальных статичных экранах только 8 clock cells, в Terminal model-only. Desktop сохраняет прежний bounded batch16, ClockBus notification rearm/selfwake; VGA остаётся только у desktop, с registry не держится guard при рисовании.

### GREEN

Новый `CARGO_TARGET_DIR=target/os-60-rust-a1`, полный блок [README](../../../README.md#проверка-в-изолированных-вм) в обоих профилях, каждый QEMU `-snapshot -nic none`.

| Профиль | Код check / test / bootimage | Успешные тесты | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0 / 0 / 0 | 123 | 1042944 | `CD8B598D1BB24EE5332884623B39F37FA37BF631436EF15A864FDE4606C528FD` |
| qemu-power | 0 / 0 / 0 | 123 | 1046016 | `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7` |

Сравнены [ok] имена с OS-59: оба профиля имеют одинаковые 123 уникальных, все 119 прежних +4, ни одного потерянного. Исторический test name menu_draws_all_three_choices_in_guest_vga оставлен для сверки; теперь полный 2000-word expected VGA для каждого из четырёх вариантов, первые три label/атрибуты/границы/часы не ослаблены, добавлены четвёртая строка и её highlight. Старый navigation test проверяет четыре app и wrap, System Info tests адаптированы к двум Up от Terminal вместо одного, прежние timer/memory/format assertions сохранены. Новые:
- `blog_os::desktop::tests::task_manager_four_menu_choices_and_twenty_entries_keep_selection`: обе стороны полного циклического выбора, 20 входов/Esc с тем же selected, actual две Future и неизменная registry, вызов refresh уже вне окна не меняет ни одного u16.
- `blog_os::desktop::tests::task_manager_live_sorted_rows_and_shrinking_tail_are_bounded`: actual 12 живых Future (одна short +11 long names, reverse spawn), первые 10 по ID, header/границы/атрибуты/точные поля, Showing 10 of 12, после Drop 11 — Showing 1 of 1, строки/хвост очищены, все клетки вне table/count совпали, после Drop оставшейся вся таблица пустая и Showing 0 of 0.
- `blog_os::desktop::tests::task_manager_maximum_numeric_fields_and_long_name_stay_inside_last_row`: controlled u64::MAX ID/polls и имя ограничено 24, state Waiting, все 74 клетки в последней видимой строке, все остальные 1926 слов неизменны. Контрольные поля только test fixture, не production.
- `blog_os::task::keyboard::budget_tests::manager_clock_same_text_r_and_escape_route_updates_only_active_window`: действительный ClockBus и поток Set1; latest None→None (тот же placeholder, новый sequence) обновил второй actual task, R 0x13/0x93 без clock добавил свежую третью строку, simultaneous clock+Esc Set1 вернул в Menu выбранного Task Manager, следующее уведомление изменило только разрешённые 8 clock cells, snapshot exact unchanged.

Все 4 [ok] в обоих профилях; логи `../runtime-checks/os-60-rust-a1/{default,qemu-power}-{check,test,bootimage}.log`, results.json; git diff --check exit 0. Прежние warnings nightly остаются.

### Реальные PS/2/VGA, ps и Task Manager

Power-образ собственного свежего target, QEMU PC/TCG `-snapshot -nic none` при 128 и 256 МиБ. Внешний observer `observe60.py` определил по ELF llvm-nm REGISTRY 0x2777e8/4808 B, READY_SLOTS 0x278ab0/800 B, CLOCK 0x2777b8/48 B; QMP read-only наблюдал 100 слотов (8 B header, 48 B row, реальные name pointer/length, token, ID, polls, flag), два чтения для стабильности, actual ready bits/clock sequence. Это layout конкретной компиляции, не стабильный ABI Rust; без guest instrumentation. Первоначально только desktop ID0/token0x80/polls2 и clock ID1/token0x101/polls1; actual idle Waiting. Реальными PS/2 Up/Down проверены четыре label, обе wrap, selected marker col26. Terminal help ровно 27, help ps, p+Tab→ps, ps extra Usage: ps; ps показал desktop Running51 / clock Waiting2 (actual registry до/после desktop46→52, clock2→2) в обеих ВМ. touch/write tm.txt Test60, dir 1 файл/6 B до открытия Task Manager.

Обе ВМ в Task Manager: те же реальные ID0/name desktop и ID1/name clock, 74 колонки в строках, заголовок/границы/пустые хвосты проверены, Showing 2 of 2. Счётчики в окне попадают между registry до/после (после ввода уже возможен дополнительный poll). В каждой ВМ:

| Сценарий | Таблица desktop Running / clock Waiting | Registry before→after desktop / clock | Полное сравнение 2000 VGA u16 |
|---|---|---|---|
| Вход | 154 / 5 | 153→155 / 5→5 | начальный кадр |
| Idle 2.172 s без клавиш | 157 / 7 | 155→157 / 5→7 | только [63,716,796] (clock + last POLLS cells y8/y9 col76) |
| R | 158 / 7 | 157→159 / 7→7 | только [716], CLOCK seq/text тот же |
| Esc + idle | Menu selected Task Manager | те же ID/token | только [63], никакого stale Task Manager redraw |

Clock 128: seq5 23:36:03→seq7 23:36:05, R тот же seq7, после Esc seq8 23:36:06. Clock 256: seq5 23:37:04→seq7 23:37:06, R тот же seq7, после Esc seq8 23:37:07. Все 2000 u16 сравнены, изменились только указанные cells, за пределы окна вывод не выходил, границы/атрибуты сохранены. В каждой ВМ сохранены пять полноразмерных бинарных снимков (manager-entry, manager-idle, manager-r, esc-before/after) ×4000 B и SHA256 в логах. После первого входа — 20 дополнительных циклов Enter/Esc, каждый раз выбранный Task Manager и те же реальные ID/name, actual registry до/после с точно теми же двумя ID/token. Нет дополнительных задач, нет команды остановки в UI или help.

Регрессии на обеих ВМ: Info Ticks 199→199 до R→209 (128), 195→195 до R→211 (256); CLOCK patch только [62,63] Info128/[63] Info256; Calculator сохранил 6*7_, часы diff [63], Enter42. После двадцати циклов и других окон type tm.txt вернул Test60, dir 1 файл/6 B. Terminal color0a, draft echo ac Left, неизменны все 2000 u16 в течение host 10.0 s (128) и 10.016 s (256), caret attr0x70/normal0x0a; b→abc и history восемь ранее введённых строк в верном порядке, 12/12 echo tm1–12, Backspace badx→bad. Mem 126230528 B/120 MiB (128) и 260448256 B/248 MiB (256), по 2 региона. Final same only desktop0/token0x80 + clock1/token0x101 обе Waiting, polls654/33 (128) и 653/32 (256). Обе QEMU/scripts exit 0 первой попыткой; при кратком разрыве связи GUI128 закончилась в фоне, полный лог и exit получены после восстановления без повторного запуска. Логи `../runtime-checks/os-60-rust-a1/gui-128.log`, `gui-256.log`, `observe60.py`, 10 raw VGA `vga-{128,256}-*.bin`. Шесть прежних demo SHA256 повторно совпали.

Ограничения: single-core/current 2 Future, общий registry100, ограничено 10 видимых строк с явным total; задача не расширена до прокрутки/управления задачами. POLLS — вызовы Future::poll, а не проценты CPU. Физическое время/энергопотребление отдельно не измерены.


### Независимая приёмка OS-60

**Lead ОДОБРЕНО; Review PASS (123+123, 28/28+28/28)**. Отдельный свежий target `OS-60-Review-a1`, оба полных блока README: 119 прежних +4 новых [ok], 6 exit 0, те же SHA256/размеры, по шесть изолированных тестовых QEMU на профиль. Независимый QMP/ELF observer на собственной power-сборке; 128/256 МиБ с первой попытки, оба exit 0. Menu4 order/wrap в обе стороны; ps ID0 desktop Running53, ID1 clock Waiting3, QMP before/after подтверждают. Task Manager отображал 293/14 (128) и 292/14 (256) при входе, те же ID/name и соответствующие registry bounds; за 5.047 s без клавиш в обеих ВМ sequence14→18, displayed desktop→297, clock14→18, registry297/18 обе. Точное сравнение всех 2000 u16: diff [63,716,796] (clock + поля POLLS), R→300/19, confined same cells; отдельный Rust R-испытание выше подтвердило увеличение desktop счётчика при неизменном clock sequence. Esc возвращает выбранный Task Manager и idle diff только [63], без stale redraw; 20 дополнительных Enter/Esc, те же два реальных ID/token128/257. Таблица 74 колонки, face attr0x70, border/tails/Showing 2 of 2. help27/help ps/Tab/Usage, нет stop/kill.

В обеих ВМ Terminal draft/caret/color при 2 s idle неизменны, insert abc/Backspace badx→bad, история сохранялась; mem120/248 MiB. System Info Ticks433→437 (128),430→437 (256) только R; Calculator42, idle clock patch только63. RAMFS `check60.txt` = review60, dir1/8 до/после всех входов. Финальный ps IDs0/1 с polls465/27, actual registry466/27 обе Waiting с теми же token. Сохранены 24 raw VGA frames ×4000 B; логи `../runtime-checks/OS-60-Review-a1/build.log`, `guest-128-a1.txt`, `guest-256-a1.txt`, `observe60-review.py` и `vga-*`. Шесть прежних demo SHA совпали. Review и Lead сверили исходники, RED, GREEN, полный VGA и CHECKS; no guest instrumentation, single-core/100 registry/10 visible rows with count, нет CPU%/stop tasks. Coordinator разрешил завершение карточки.


## OS-61

Основа: `676b836ac6a6bed9801f044cccdfb21716d4e882`; ветка `feature/os-61-runtime-regression`. Карточка только регрессионная: изменён один разрешённый src/task/executor.rs, ровно +192 строки внутри прежнего `#[cfg(test)] mod timer_tests`; production-код, IRQ, Timer/Executor, queue, desktop/clock, RAMFS, команды и heap не изменены. Никаких искусственных дефектов/RED.

### Baseline до правок, затем GREEN

До любых правок свежий `target/os-61-rust-a1`: полный блок README оба профиля, все 6 exit 0, 123+123 [ok], SHA/размеры совпали с принятой OS-60. После добавления регрессий — новый `target/os-61-rust-a2`, полный [README](../../../README.md#проверка-в-изолированных-вм) в обоих профилях, каждый QEMU `-snapshot -nic none`.

| Версия | Профиль | Код check/test/bootimage | [ok] | Образ, байт | SHA256 |
|---|---|---|---:|---:|---|
| baseline a1 | default | 0/0/0 | 123 | 1042944 | `CD8B598D1BB24EE5332884623B39F37FA37BF631436EF15A864FDE4606C528FD` |
| baseline a1 | qemu-power | 0/0/0 | 123 | 1046016 | `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7` |
| test a2 | default | 0/0/0 | 125 | 1042944 | `CD8B598D1BB24EE5332884623B39F37FA37BF631436EF15A864FDE4606C528FD` |
| test a2 | qemu-power | 0/0/0 | 125 | 1046016 | `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7` |

Все 123 прежних имени сохранены, ни одного потерянного, 2 новых, оба профиля имеют одинаковые 125 уникальных имён. Побайтовый SHA256/размер production-образов **не изменился** в сравнении с accepted OS-60 и собственным baseline. Логи `../runtime-checks/os-61-rust-a1/` и `os-61-rust-a2/`: {default,qemu-power}-{check,test,bootimage}.log, results.json. Прежние warnings nightly, git diff --check exit 0.

Два новых действительных гостевых теста:
- `blog_os::task::executor::timer_tests::real_timer_and_genuine_scancode_ready_before_one_pass_duplicate_wakes_coalesce`: реальный Executor, production ScancodeStream с IRQ-facing add_scancode и декодером Set1 (байты a make/break и b make/break поданы в test), real IRQ0 ticks/HLT, Timer::wait_until с deadline19, обе Future сначала Waiting/polls1, не poll по каждому тику; deadline и key queue готовы до одного pass, service_due один раз, 1000 duplicate wake каждого настоящего Waker дали ровно две ready постановки, обе Future Running/polls2 и completion по одному, raw4 и точные Unicode a,b, порядок/отсутствие повторной обработки; после завершения registry пуст, ещё 1000 stale wake и новый проход не создают готовых задач или новых completion. ScancodeStream инициализируется только в этом library test, очередь полностью осушена. Ввод через реальные PS/2 ключи в production проверен отдельно ниже.
- `blog_os::task::executor::timer_tests::cancel_pending_executor_timer_restart_reuses_slot_without_stale_wake_or_old_deadline`: actual Executor и Timer с детерминированным tick counter, старая Future Waiting/polls1, Drop до её deadline105 отменяет регистрацию; переживший Waker старого поколения не будит новую Future другого TaskId в том же слоте. Новая регистрация 110 не Busy, 101..109 (включая old deadline105) и 1000 stale wake на каждом тике не меняют copied registry/polls1; service 110 exactly once, ещё 1000 duplicate wakes старого/нового оставляют одну ready постановку, replacement завершён Running/polls2 единожды, старый completion0, новый1; после Drop/stale wake registry пуст и повторного polling нет.


### Production-регрессия 128/256 МиБ

Собственный power-образ a2, QEMU PC/TCG `-snapshot -nic none`, genuine PS/2 send-key, QMP read-only наблюдение. ELF llvm-nm этой компиляции: REGISTRY 0x2777e8/4808 B, READY_SLOTS 0x278ab0/800 B, CLOCK 0x2777b8/48 B, TIMER_TICKS 0x278dd8/8 B; разметка конкретной сборки (не стабильный Rust ABI), фактические name pointer/length/token/ID/polls/running и ready bits, coherent snapshots по sequence/двойному чтению registry. Диагностический код не вводился. Первый внешний `observe61.py` на обеих ВМ выполнил 60s idle, 20×4 app visits, 30/30 echo, history, 72/73, actual second edit до ответа abc; при печати строки отчёта произошло host `UnicodeEncodeError` (символ стрелки не кодировался cp1251), script exit1, обе QEMU exit0, заключительные проверки после edit не выполнены. Эти логи и raw frames сохранены без изменений (`gui-128.log`, `gui-256.log`). Исправлена только ASCII-строка вывода и имена новых кадров во внешнем `observe61-a2.py`, без повторной сборки/правки ядра; полный сценарий повторён в двух свежих ВМ, обе script и QEMU exit0, следующие факты относятся к завершённому повтору.

| ОЗУ | Host idle (без единого send-key) | IRQ0 ticks | Clock seq | RTC guest | Actual polls desktop ID0 / clock ID1 | VGA изменения |
|---|---:|---|---|---|---|---|
| 128 МиБ | 60.078 s | 2→1096 (+1094) | 1→58 (+57) | 23:50:12→23:51:12 | 2→59 (+57) / 1→58 (+57) | только [60] |
| 256 МиБ | 60.079 s | 2→1096 (+1094) | 1→58 (+57) | 23:50:18→23:51:18 | 2→59 (+57) / 1→58 (+57) | только [60] |

Обе ВМ в Menu, stable IDs/tokens desktop0/0x80 clock1/0x101, Waiting в обоих idle snapshots. 57 реальных обновлений за ≥60s (≈0.949/s, 1094 PIT ticks / 19 ≈57.58), poll delta каждой реальной Future точно равен seq delta, никакого constant selfwake; все 2000 u16 VGA сравнены, неизменны все клетки кроме индекса60 в clock header, attr0x70. Кадры и SHA в логах. Время наблюдённого RTC guest не локальная временная зона пользователя.

20 полных кругов, каждый четыре приложения real Enter/Esc, 80 посещений в каждой ВМ (не только выбор меню): Terminal history точно исходные семь строк help, help ps, touch regression.txt, write regression.txt Test61, dir, echo sentinel1, echo sentinel2 при каждом посещении; Calculator каждый раз 6*7→42, System Info R увеличивал Ticks, Task Manager actual IDs0/1 и корректные имена/строки, Esc сохранял выбранный пункт, Down оборачивался после четвёртого. Каждый круг сверял те же два actual registry ID/token. Всего на 80 visits/20 кругов 500 QMP send-key calls за 17.641 s (128) и 17.484 s (256). Sentinel RAMFS до/после — regression.txt=Test61, dir 1 файл/6 B; history неизменна на всех 20 кругах. Help 27, menu4, две настоящие задачи.

30 команд echo r01…r30 в каждой ВМ: до отправки следующей проверена ровно одна строка ответа соответствующим уникальным payload, ровно один возвращённый prompt и полная VGA строка команды; все 30 кадров отдельно сохранены. Фактический темп: QMP hold-time 10 ms, sleep/delay25 ms между send-key (не физическая скорость клавиатуры), всего 270 send-key calls в блоке echo.

| ОЗУ | Host seconds | send-key/s | seq before→after | Actual desktop polls | Actual clock polls |
|---|---:|---:|---|---|---|
| 128 МиБ | 7.860 | 34.3511 | 79→87 (+8) | 1374→1920 (+546) | 79→87 (+8) |
| 256 МиБ | 7.890 | 34.2205 | 79→86 (+7) | 1373→1918 (+545) | 79→86 (+7) |

Clock продолжал обновляться при интенсивном вводе; число polls desktop соответствует реальному вводу make/release и coalesced clock updates, все exact ответы без пропуска/дублирования. History сразу после echo ровно последние 8 в порядке echo r23…echo r30, Up вернул echo r30, Down восстановил пустой draft. Лимит: 72-символьная команда echo +67 a видна целиком, 73-й sentinel z отвергнут, все 2000 VGA u16 совпали до/после (SHA256 `CB2B3AC1C67356293990606BB6466BEAE10BFC9E8316A77F58CE4216B53D9277` в обеих ВМ), Enter выводит ровно 67 a. Реальный p+Tab→ps и registry bounds: desktop Running2094/clock Waiting89 (128),2093/89 (256), Usage: ps при лишнем аргументе.

Color 0a, draft echo ac, Left (caret col10 attr0x70, соседний attr0x0a). Дождались смены фактического CLOCK sequence и секунды в Terminal с неизменностью всех 2000 слов, затем сразу QMP x/Backspace/b и Enter → ровно abc. 128: seq90/23:51:45→91/23:51:46; 256: seq90/23:51:51→91/23:51:52. Измеренное host время между обнаружением нового seq и началом инжекции 0.0 s по разрешению host monotonic (не физическая одновременность). Draft raw before/after identical, правильное исправление и каретка сохранены. Mem 126230528 B=120 MiB (128), 260448256 B=248 MiB (256), 2 региона. После Esc и повторного входа type/dir regression.txt точны; до конца те же реальные ID/token, polls desktop2216/clock91 (128),2215/92 (256), Waiting. Всего 1056 QMP send-key calls в каждом завершённом сценарии (hold10/delay25), no lost input.

Обе QEMU и scripts a2 exit0. Полные логи `../runtime-checks/os-61-rust-a2/gui-128-a2.log`, `gui-256-a2.log`, observer `observe61-a2.py`; 72 raw VGA ×4000 B в завершённом повторе (`vga-a2-*`, включая 30 numbered responses в каждой ВМ, idle60/draft/line boundary), всего 144 raw frames с первыми попытками. Шесть прежних demo SHA256 повторно совпали. Ограничения single-core, 19 PIT ticks на период, observed host/RTC cadence не физическая точность/энергопотребление. QMP виртуальное оборудование и контролируемый тестовый ввод, не измерение физической клавиатуры. Production неизменен.


### Независимая приёмка OS-61

**Lead ОДОБРЕНО; Review PASS (125+125, 24/24+24/24)**. Отдельный свежий target `OS-61-Review-a1`, оба полных блока README: 123 прежних +2 новых [ok], 6 exit 0, те же SHA256/размеры production-образов, что baseline и OS-60, по шесть изолированных тестовых QEMU на профиль. Независимый QMP/ELF observer на собственной power-сборке; 128/256 МиБ с первой попытки, оба exit 0. Menu idle 60.156 s в каждой ВМ, 0 keys, seq1→58 (+57), PIT2→1097 (128)/3→1098 (256), обе +1095; desktop ID0 polls2→59 и clock ID1 polls1→58 (оба +57). По 10-секундным отрезкам наблюдались [9,10,9,10,10,9] и [9,10,10,9,10,9] новых sequence, среднее 0.948/s, нет constant selfwake; все 2000 u16 сравнены, только clock idx[60] и [60,63] соответственно. 20 полных кругов в каждой ВМ: 80 entry +80 Esc +240 send-key calls, выбор и ровно две actual identity/token неизменны, seq71→91/92. Все восемь исходных строк history в точности сохранены, RAMFS check61.txt=persist61, dir 1 файл/9 B неизменны.

| ОЗУ | 30 echo exact | QMP send-key calls (hold35 ms, delay75 ms) | Host seconds / calls/s | ΔPIT | Δseq | Δpolls desktop / clock |
|---|---|---:|---|---:|---:|---|
| 128 МиБ | 30/30 | 330 | 26.765 / 12.33 | +488 | +25 | +685 / +25 |
| 256 МиБ | 30/30 | 330 | 26.671 / 12.37 | +486 | +26 | +686 / +26 |

Каждый из 30 raw кадров на каждой ВМ независимо декодирован: точные command/one response/new prompt; история ровно echo r6123…r6130 в порядке, Up и Down возвращает пустой draft. 72 принят, 73-й sentinel q отвергнут, p+Tab→ps и actual registry, color0a/caret70, все 2000 слов неизменны на переходе seq133→134; вставка/Backspace/повторная вставка дали один abc. Mem120/248, menu/Calc42/System Info R Ticks2569→2586 (128),2568→2585 (256), Task Manager polls/clock bounded после ввода, RAMFS сохранена. Финальный registry desktop ID0/token128 и clock ID1/token257, обе Waiting, polls2127/139 и2128/139. 80 raw VGA frames ×4000 B (включая 60 numbered echo); логи `../runtime-checks/OS-61-Review-a1/build.log`, `guest-128-a1.txt`, `guest-256-a1.txt`, `observe61-review.py`. Lead и Review проверили также 72 raw frames Rust завершённого повтора, сверили SHA/diffs idle/72/73/draft и exact echo responses; исходная host Unicode ошибка и отдельный повтор отражены. Source diff ровно +192 cfg(test), без production changes. Шесть прежних demo SHA совпали. Физическая точность/энергопотребление не измерялись; Coordinator разрешил завершение карточки.


## OS-62

Основа выпуска: `6df4548575b73d76beadcd46bfa292bd330fb3be` (принятая OS-61); отдельная ветка `feature/os-62-runtime-release`. Карточка release-only: исходники не менялись, искусственный RED не нужен. Перед изменением README и копированием образа проверены HEAD/ветка/чистое дерево, отсутствие demo/runtime.bin, git check-ignore и SHA256 шести исходных demo. Все шесть значений точно совпали с OS-53. Никаких сборок поверх прежнего target или образов.

### Свежий прогон и локальный выпуск

Новый `CARGO_TARGET_DIR=target/os-62-rust-a1`, весь [блок двух профилей](../../../README.md#проверка-в-изолированных-вм) до редактирования документации; каждый QEMU `-snapshot -nic none`.

| Профиль | Код check/test/bootimage | [ok] | Образ, байт | SHA256 |
|---|---|---:|---:|---|
| default | 0/0/0 | 125 | 1042944 | `CD8B598D1BB24EE5332884623B39F37FA37BF631436EF15A864FDE4606C528FD` |
| qemu-power | 0/0/0 | 125 | 1046016 | `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7` |

125 уникальных имён [ok] в каждом профиле, те же 125 имён, что в принятой OS-61, SHA/размеры обоих production совпали. Все шесть exit0, SHA снят до следующей сборки; логи `../runtime-checks/os-62-rust-a1/{default,qemu-power}-{check,test,bootimage}.log`, results.json.

Перед копией сверены абсолютные разрешённые source и demo пути, отсутствующая destination, actual power SHA256/size, `git check-ignore -v -- demo/runtime.bin` → `.gitignore:9:/demo/` и `git ls-files -- demo/runtime.bin` пуст. Выполнена ровно одна исключающая перезапись операция File.Copy(source,destination,false). Файл:

- `C:\Users\Sadul\Desktop\my osss\SadulOS\demo\runtime.bin`
- **1046016 байт**, SHA256 `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7`.
- Профиль qemu-power, source SHA `6df4548575b73d76beadcd46bfa292bd330fb3be`; совпал с только что собранным power из нового target. Default не скопирован. Путь свободен, fallback не понадобился.

Локальный игнорируемый образ не индексируется, раньше существовавшие файлы не перезаписывались. `../runtime-checks/os-62-rust-a1/release-copy-proof.txt` содержит pre/post SHA прежних шести, source/dest, hash/bytes, проверку ignore. README добавлен новый актуальный раздел OS-62 с реальной командой запуска без сборки, коротким показом и ограничениями/кооперативным выполнением, все исторические разделы OS-52 и старше сохранены.

### Запуск из новых PowerShell без сборки

В каждом из шести запусков новая отдельная PowerShell `pwsh -NoLogo -NoProfile` с собственным PID. Выполнены Set-Location -LiteralPath 'C:\Users\Sadul\Desktop\my osss\SadulOS', . .\env.ps1, Get-FileHash -LiteralPath '.\demo\runtime.bin' -Algorithm SHA256 по README. Никакого Cargo/сборки; QEMU открывала именно `demo/runtime.bin`, а не target. Базовые аргументы команды README сохранены точно:

~~~powershell
qemu-system-x86_64 -machine pc -accel tcg -m 128M -drive "format=raw,file=demo/runtime.bin" -snapshot -nic none
~~~

Для наблюдения внешним скриптом `observe62.py` добавлены только `-display none -serial none -monitor none -qmp stdio`; для 256 МиБ изменён -m. В логах каждого процесса команда QEMU_ARGS, NEW POWERSHELL PID, размер/SHA actual released file. Наблюдение с QMP и ELF новой соответствующей power-сборки (REGISTRY 0x2777e8/4808 B, READY_SLOTS 0x278ab0/800 B, CLOCK 0x2777b8/48 B), реальные имена/ID/token/state/polls по stable copied registry и atomic ready bits; разметка конкретной компиляции, не стабильный ABI Rust; диагностика в ядро не добавлялась.

### Короткий показ на 128/256

Реальные PS/2 menu4 Terminal/Calculator/System Info/Task Manager, порядок/Up/Down/wrap, help ровно 27, help ps, p+Tab→ps и ps extra Usage: ps. Две настоящие задачи ID0 desktop и ID1 clock, tokens0x80/0x101, первоначальные polls2/1, Waiting. Menu idle 5.063 s без клавиш: обе ВМ растут actual polls и seq, сравнение всех 2000 u16 VGA, за пределами clock patch изменений нет.

| ОЗУ | Menu clock / seq | Actual polls desktop/clock | VGA diff | ps №1 / №2 (desktop Running, clock Waiting) | Terminal idle |
|---|---|---|---|---|---|
| 128 МиБ | 00:03:55→00:04:00 /1→6 | 2→7 /1→6 | [60,62,63] | 56/7 →67/12 | 5.062 s, clock polls7→12 |
| 256 МиБ | 00:04:06→00:04:10 /1→5 | 2→6 /1→5 | [62,63] | 56/7 →66/12 | 5.062 s, clock polls7→12 |

У каждого ps ровно header+2 actual строки 74 cols, printed polls попадают в реальные registry bounds: 128 before→after desktop51→57/62→68; 256 51→56/61→67, clock7→7/12→12 обе. Между ps без клавиш все 2000 слов Terminal совпали. `touch hello.txt`, `write hello.txt Hello SadulOS!`, `type hello.txt` и dir 1 файл/14 B; Esc/Up/Enter Task Manager из выбранного Terminal. В окне те же имена/ID, при входе/idle/R:

| ОЗУ | Manager entry → idle → R (desktop/clock polls) | Idle full VGA diff | R diff |
|---|---|---|---|
| 128 МиБ | 237/16 →240/18 →241/18 | [63,715,716,796] | [716] |
| 256 МиБ | 236/16 →239/18 →240/18 | [63,716,796] | [715,716] |

Idle 2.15 s, CLOCK seq16→18, R при том же seq, только header/table cells; actual registry bounds для каждого в логах. После Esc menu clock patch только index63, selected Task Manager retained, Down→Terminal, type/dir точно те же Hello SadulOS!/1 файл14 B. Calculator 6*7→42, expression сохранено при clock-only patch; System Info boot120/248 MiB, Ticks402→402→418 (128),403→403→418 (256), последнее изменение по R. Terminal color0a/caret/draft echo ac Left: все VGA words unchanged 2.15s, b→abc, mem126230528 B=120 MiB и260448256 B=248 MiB (2 regions). Final same IDs/token, Waiting, polls372/26 (128),371/26 (256). Обе demo-сессии и QEMU exit0; cleanup QMP quit после успешного наблюдения, не проверка питания. Логи `demo-128-a1.log`, `demo-256-a1.log` и 8 raw VGA кадров ×4000 B в `../runtime-checks/os-62-rust-a1/`.

### Reboot и shutdown в разных гостях

Отдельные четыре QEMU с тем же named release/power и `-snapshot -nic none`, в каждой новая PowerShell. 128/256 reboot: в Terminal touch/write reset.txt=before-reset, type/dir1/12 B, четыре команды в history. `reboot extra` → Usage: reboot без действия. Только действительная PS/2 гостевая команда `reboot` вызвала QMP RESET guest=true, reason=guest-reset (2 наблюдённых события в каждом запуске), снова Menu4 с начальным выбором Terminal и двумя заново зарегистрированными Future; после Enter history пуст, dir Files: 0  Bytes: 0, type reset.txt → Not found. Никаких system_reset/QMP инициирующих команд; после завершённой проверки QMP quit для cleanup, QEMU exit0. Логи `reboot-128-a1.log`, `reboot-256-a1.log`.

128/256 shutdown, другие отдельные новые гостевые процессы: `shutdown extra` → Usage: shutdown, затем PS/2 гостевая `shutdown` вызвала QMP SHUTDOWN guest=true, reason=guest-shutdown, естественный process exit0, без QMP quit/system_powerdown как подмены успешного завершения. Логи `shutdown-128-a1.log`, `shutdown-256-a1.log`. Все 6 внешних scripts exit0 с первой попытки, действия питания исключительно virtual guest PC/TCG, физический ПК не затрагивался.

После всех запусков повторно SHA256 release `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7` (1046016 B) и все шесть прежних demo совпали; git check-ignore и git ls-files demo пуст, только разрешённые документы изменены, git diff --check exit 0. Single-core/cooperative Future, 100 live slots, idle HLT, 19 ticks, 16 raw scancode/poll, Task Manager до10 строк с total, POLLS не CPU%, нет stop/kill. RAMFS volatile16×512 B, 72 chars, без записи на host/image, без сети/редактора/файлового менеджера; guest RTC и физическая точность/энергопотребление отдельно не измерены.

### Независимая приёмка OS-62

**Lead ОДОБРЕНО; Review PASS (125+125, demo26/26+26/26, reboot6/6+6/6, shutdown2/2+2/2)**. Независимый свежий target `OS-62-Review-a1`, оба полных блока README: те же 125 уникальных имён [ok], все 6 exit0, по шесть safe test QEMU на профиль. SHA256/размеры default и qemu-power точно совпали с таблицей выше; release runtime.bin actual hash/bytes совпали до/после. Шесть прежних demo SHA неизменны, release ignored/untracked. Проверка actual release из отдельной новой pwsh PID11936 version7.7.0 -NoProfile, Set-Location/env/Get-FileHash, никакого Cargo, точные base flags README с QMP observer extras. Шесть отдельных ВМ, все observer/process exit0 с первой попытки, 24 raw VGA frames ×4000 B.

В обеих demo ВМ меню4 и clock-only diff idx63, help27/Tab/Usage. ps ID0 desktop20→31, ID1 clock2→7 после5.047 s без клавиш, все 2000 u16 Terminal равны, printed polls попали в actual registry bounds. hello.txt=Hello SadulOS!, dir1 файл/14 B через Esc/приложения. Task Manager 128 entry203/13→207/16 (seq13→16; diff[60,62,63,716,796]); 256 entry205/14→208/17 (seq14→17; diff[63,716,796]) после3.125 s без клавиш, R209/17 bounded; Esc clock-only diff[63], selection retained. Terminal hidden clock/draft/caret/color/abc, Calc42, System Info R Ticks440→457 (128)/422→438 (256), memory120/248 MiB. Стабильные две actual TaskId/token128/257.

Две отдельные reboot ВМ: invalid arg без эффекта, actual PS/2 reboot вызывает RESET guest:true reason:guest-reset (2 события на запуск), новый Menu с polls182/7→2/1, history[] и dir0. Две другие shutdown ВМ: actual PS/2 shutdown вызывает SHUTDOWN guest:true reason:guest-shutdown, естественный process exit0, не QMP quit. QMP quit только cleanup уже проверенных demo/reboot, без host power. Независимые доказательства `../runtime-checks/OS-62-Review-a1/{build.log,new-powershell-run.ps1,new-powershell-proof.txt,observe62-review.py,guest-{128,256}-{demo,reboot,shutdown}-a1.txt,vga-*}`. Lead также независимо сверил actual image и source SHA, exclusive copy proof, все восемь raw VGA frames Rust, шесть отдельных PowerShell logs, README current/historical sections, tests and scope. No production changes; old images intact; Coordinator разрешил завершение карточки.


## FIX-IRQ1

Отдельное исправление по аудиту OS-53–62 перед OS-63: ветка `fix/runtime-irq1-queue-audit` от принятой OS-62 `3423fc79192f021c97d8378d4fa3e165a4b3888b`, вне 25 карточек. Код только `src/task/keyboard.rs` (включая тесты), текущие пояснения README и новый протокол, без изменения старых карточек, коммитов, Cargo.toml/lock/config, размера кучи, прерываний EOI, файлов RAMFS или количества команд/задач.

### Причина и RED до исправления

Независимый аудит подтвердил по исходнику закреплённой crossbeam-queue 0.3.12 и production ELF условие зависания старой IRQ1 ArrayQueue (`../runtime-checks/OS-53-62-audit-review-a1/irq-source-elf-proof.txt`). При 100/100 занятых элементах, one_lap128, head0, tail128, stamp1, consumer pop успешно сдвигает head0→1, но до release stamp может быть прерван IRQ1. Producer видит неосвобождённую ячейку, stamp+128==tail+1, full-check head1+128!=tail128, повторяет попытку, ожидая consumer, который на том же ядре не может продолжить работу до возврата из IRQ1. Старая очередь совпадала с базой fa629354; динамическое зависание в QEMU не наблюдалось. Обычная регрессия не покрывала этого временного окна; push Err также тихо терял raw byte.

До изменения поведения вынесены обе прежние queue.pop в один helper с test-only проверкой IF непосредственно перед actual pop. Release-поведение не менялось. Добавлен тест, требующий защищённого dequeue и восстановления IF. В свежем `target/fix-irq1-rust-red-a1` обе команды cargo test --lib (default и qemu-power, -snapshot -nic none) достигли действительного прежнего ScancodeStream с IRQ enabled в существующем OS-61 тесте `real_timer_and_genuine_scancode_ready_before_one_pass_duplicate_wakes_coalesce`; обе **exit35**, наблюдаемый guest panic `IRQ1 consumer pop must run with interrupts disabled` на keyboard.rs:52:5. Это воспроизведение нарушенного защитного инварианта, не искусственно вызванное зависание. Сохранены `../runtime-checks/fix-irq1-rust-red-a1/{default,qemu-power}-red-test.log`, results.json.

### Исправление и GREEN

Private SPSC ring [AtomicU8;101], реальная ёмкость 100, один IRQ1 producer, один desktop consumer. Индексы в 0..100, next wrap; producer Acquire head, relaxed own tail и store byte, Release tail; consumer Acquire tail, relaxed own head/byte и Release head. Никаких циклов retry/CAS/ожидания в producer ring (включая full), без heap/unsafe. Оба fast/register/recheck пути вызывают единый dequeue: короткий without_interrupts, restores prior IF. Waker register/take, decoder, route/VGA и await вне маски; IRQ1 notify на каждом accepted или rejected byte, existing numeric Waker coalescing, EOI неизменён. При full или quarantine incoming rejected и счётчик насыщается на u64::MAX; счётчик внутренний, на текущий эпизод, не включает ещё не потреблённую старую очередь. Пока ненулевой, новые байты не принимаются. Consumer O(1) head=tail, clear rejected, generation+1 под той же короткой маской; discarded backlog не воспроизводится. DesktopDecoder использует фактическое поколение до каждого доставленного байта и по завершении poll даже при Pending без байтов, пересоздаёт реальный Keyboard (Set1/E0/E1/modifiers), no fake scancode и no replay. Физически удерживаемые клавиши, потерянные байты и осиротевший суффикс последовательности после сброса точно не восстановить; ранее выполненные команды не отменяются. Stream<Item=u8> и budget16 raw/poll, clock и RAMFS остаются прежними.

Четыре новых guest [ok] в обоих профилях, 125 старых имён сохранены:
- `irq1_queue_dequeue_masks_if_and_restores_prior_state`: IF enabled/disabled, empty/full dequeue path, invariant actual pop.
- `irq1_ring_wrap_and_full_quarantine_are_bounded_and_do_not_replay`: 100 accepted, wrap order, до release head 101-й immediate rejection, occupied head intact; count 1→3, wake count 1→2 с coalescence без дополнительного Waker; whole backlog invalidated by head=tail, clear count, generation increments once, exact reuse all100, повторный эпизод. В a2 явно установлен boundary fixture rejected=u64::MAX после фактического overflow, реальный producer насыщается, reset clears.
- `irq1_fast_register_recheck_and_loss_notifications_restore_if`: реальные fast path/recheck, arrival и overflow между register/recheck, no stale bytes, prior IF both states/wake.
- `irq1_loss_resets_live_shift_and_extended_prefix_before_new_input`: actual Set1 Shift make→A, lost break, first a arrives после flush в register/recheck, generation reset before decode и b; partial E0 + lost continuation, пустой poll reset без replay, затем a/b; в a2 также distinct E1 partial/lost 0x1d continuation, next a then b. Использованы actual ring/decoder и при тестовой инъекции IF как в IRQ; это не физическая клавиатура и не утверждение, что hardware burst достиг software full.

Fresh `target/fix-irq1-rust-a1` и после согласованного исключительно test-only уточнения E1/saturation fresh `target/fix-irq1-rust-a2`, каждый полный README block, 129 уникальных [ok] в каждом профиле, все 6 exit0 в каждой версии; ни одного имени из 125 OS-62 не удалено. Test additions внутри cfg(test), production a1/a2 точно совпал, power и ELF сравнили байт-в-байт; не повторяли сборку поверх old target.

| Профиль | check/test/bootimage | [ok] | Образ, байт | SHA256 в a1 и a2 |
|---|---|---:|---:|---|
| default | 0/0/0 | 129 | 1011712 | `AAD4DF7F6AC72EAE125D88B87317E1CE8382831D2B7E43A1ED35DCBB2CC2CD85` |
| qemu-power | 0/0/0 | 129 | 1014784 | `091D9DA938451CA85BB179EA04890ED0BBB49DF8E671465231CE5EEA19703958` |

Power ELF `blog_os` 2766776 B, SHA256 `F23A9AF929A02FAE8A344C171097B305C1C87E00CD5AC48C2E2769F4481C7F1D` в обеих версиях. Actual llvm-nm/objdump сохранён в `../runtime-checks/fix-irq1-rust-a1/irq-elf-proof.txt`: IRQ1/add_scancode/push_irq/next, dequeue + without_interrupts preserves IF, actual decoder decode/resync, AtomicWaker wake, SCANCODE_QUEUE; no ArrayQueue symbol in production, producer branch graph без retry loops. Формат ELF конкретной компиляции, не стабильный ABI. Логи сборок `../runtime-checks/fix-irq1-rust-{a1,a2}/{default,qemu-power}-{check,test,bootimage}.log`, results.json (SHA сняты сразу после каждого bootimage).

### Реальные регрессии исправленного power в QEMU

Запуски **только свежего временного target/fix-irq1-rust-a1/x86_64-blog_os/debug/bootimage-blog_os.bin**, не historical demo/runtime.bin; фактические bytes/SHA выше, новый a2 идентичен. Все -machine pc -accel tcg -m 128M/256M -drive format=raw,file=... -snapshot -nic none, headless QMP extras только для observation. Реальный ввод PS/2 send-key, чтение VGA всех 2000 u16, registry/clock/PIT read-only ELF/QMP: REGISTRY 0x2749c8/4808 B, READY_SLOTS 0x275c90/800 B, CLOCK 0x274998/48 B, TICKS 0x275fb8/8 B. Никаких изменений guest RAM для моделирования.

Первый observer `observe-fix.py`: 256 МиБ полный PASS/exit0; 128 МиБ после 60s idle и 15 кругов остановлен внешней проверкой fields=[] при снимке Task Manager (снимок не содержал полной строки в момент очистки/перерисовки), QEMU cleanup exit0, script exit1; не принят как завершённый прогон. Логи/кадры обеих попыток сохранены. Повтор `observe-fix-a2.py` на двух свежих VM той же power, без изменения ядра: ждёт две одинаковые полные таблицы с точными rows/attrs/count в пределах 5s, затем прежние полные проверки; обе завершились PASS/script exit0/QEMU exit0. Это bounded observer coherence, не ослабление проверки.

| ОЗУ | Idle60 host s, без клавиш | PIT Δ / seq Δ | Desktop/clock polls Δ | 20×4 visits / calls / host s | 60 exact echo / calls / host s / rate |
|---|---|---|---|---|---|
| 128 МиБ | 60.063 | +1094 / +57 | +57/+57 | 80 /500 /16.671 | 60/60 /540 /14.844 /36.3783 calls/s |
| 256 МиБ | 60.078 | +1094 / +57 | +57/+57 | 80 /500 /16.640 | 60/60 /540 /14.844 /36.3783 calls/s |

Idle PIT2→1096, seq1→58, desktop ID0/tok0x80 polls2→59, clock ID1/tok0x101 polls1→58 both Waiting; все VGA вне clock index60 равны, нет constant selfwake. Каждый из 20 кругов прошёл Terminal/history sentinel, Calculator 6*7=42, System Info R, Task Manager, Enter/Esc, retained selection/real IDs/tokens. RAMFS regression.txt=Test61 (6 B) сохранился; 16 файлов total6 B, 17-й touch → Directory full, dir unchanged, delete cap16/create reuse slot, очищены тестовые пустые файлы, оригинал retained. 60 отдельно записанных numbered echo r01…r60 в каждой ВМ, каждое ровно command/one response/new prompt; 120 raw frames декодированы повторно. 540 вызовов hold10 ms/delay25 ms, elapsed/rate как выше, clock seq92→106 (+14) и polls +14, desktop polls2451→3545 (128)/2447→3541 (256) (+1094). History exactly latest8 r53…r60/Up and Down draft; 72 chars accepted/73rd z rejected все 2000 u16 identical, exact echo67, p+Tab→ps actual registry, Usage: ps.

Color0a и caret70, draft unchanged 10.078/10.094 s через seq109→118, далее actual second seq118→119 и x/backspace/b→abc, exact full frame before/after. Ps дважды через5s no keys, printed clock polls119→124 both, all terminal VGA unchanged, registry bounds. Manager entry3872/125 (128)/3867/125 (256) → idle3875/127 и3870/127, bounded VGA diff [63,716,796] и[63,715,716,796], R при том же seq127 →3876/127 и3871/127, diff[716]; Esc header-only index63, selected preserved. Mem126255104/260472832 B=120/248 MiB. Final same 2 IDs/tokens Waiting polls3931/128 и3926/128, file/dir retained. 1896 actual send-key calls each. Полные a2 logs `../runtime-checks/fix-irq1-rust-a1/gui-{128,256}-a2.log`, 136 ×4000 B raw frames (`vga-fix-gui-a2-*`); a1 logs `gui-{128,256}-a1.log`, successful 256 a1 raw and incomplete 128 a1 proof preserved. PS/2 controlled pace, not physical maximum or actual full keyboard saturation; software ring saturation proved by guest tests, not by claim of real IRQ hang.

### Изолированное питание гостя и образы

Другие четыре отдельных ВМ той же новой power, `observe-fix-power.py`: 128/256 reboot and shutdown, все script/process exit0. Reboot: real guest PS/2 command после touch/write/type/dir reset.txt, invalid arg leaves guest intact, actual RESET guest:true reason:guest-reset (2 events each), new Menu, tasks ID0/1 polls2/1, history[]/dir0/type Not found. QMP quit только cleanup после проверки. Shutdown: отдельные QEMU, invalid arg Usage, real guest command, actual SHUTDOWN guest:true reason:guest-shutdown, естественный process exit0, без QMP quit как результата. Логи `../runtime-checks/fix-irq1-rust-a1/{reboot,shutdown}-{128,256}-a1.log`; только guest virtual PC/TCG, host power не затронут.

Все семь прежних demo повторно сверены по SHA256 до/после; в т.ч. **исторический** runtime.bin 1046016 B `C0DBC87B054FD757F30FF3DCE92833B1109BCC3566C57F63C398CEF8D9FCC0F7`, без FIX-IRQ1. Новый отдельный demo не создавался, старые не изменялись. Текущие исходники исправлены; новый временный образ выше не заменяет release. Ограничения single-core, 100 pending bytes, overflow discard of uncertain backlog, no replay/recovery of physically held keys, no promise of lossless unbounded input; SMP/physical hardware/physical timing/energy и динамический старый IRQ hang не проверены. README distinguishes new source and old image. Старые десять разделов CHECKS оставлены неизменными. Независимая финальная приёмка: **Lead ОДОБРЕНО; Review PASS**. Coordinator разрешил отдельный локальный коммит исправления.

### Независимая приёмка FIX-IRQ1

Два свежих независимых target `fix-irq1-Review-a1` и `fix-irq1-Review-a2`: каждый 129+129 уникальных [ok] (125 прежних +4), все шесть exit0; default/power bytes/SHA выше, a1/a2 ELF и power точное совпадение, final E1/saturation test-only. Review независимо сверил actual source/ELF: producer no retry/no ArrayQueue, обе pop branches IF restore, O(1) flush, decoder reset, EOI. Logs `../runtime-checks/fix-irq1-Review-{a1,a2}/build.log`, `fix-irq1-Review-a1/irq1-fixed-source-elf-proof.txt`.

Независимый runtime 31/31+31/31, отдельный burst1+1 и shutdown1+1 (6 distinct QEMU/observer exit0 first attempts, 152 raw frames incl120 echoes). Idle60.063/60.078 s keys0 seq+57 и task polls+57; наблюдался гостевой переход полуночи, 20×4 visits, full16 RAMFS/atomic failure и сохранность, history latest8, 72/73, 10s draft/caret/color, Calc/div0/reopen42, Info/R, ps/Task Manager same actual 2 IDs/tokens. Каждая из 60 numbered echo per guest exact output; 660 keys за18.515/18.453 s =35.65/35.77 calls/s, clock+18. Actual read-only SPSC ring before(head,tail,rejected,reset_generation)=(0,0,0,0), after=(46,46,0,0), no actual rejected/reset under paced stress. Real guest RESET после 16 RAMFS файлов: guest:true, reason:guest-reset, new menu/history[]/dir0. Separate guest SHUTDOWN guest:true reason:guest-shutdown natural exit0 без QMP quit.

Burst наблюдение: unpaced QMP n2/8 exact, n16/24/32/60 доставляло только 8 символов (raw tail delta16, rejected/reset0), т.е. наблюдаемое ограничение виртуального ввода выше software ring, не доказательство переполнения кольца. При chunks≤8 реальные 60 chars/120 raw bytes доставлены точно, изолированное echo one response, elapsed2.344/2.343 s, очередь drained, rejected/reset0 и 2 real tasks. Логи `../runtime-checks/fix-irq1-Review-a1/{audit-{128,256}-{runtime,burst,shutdown}.txt,observe-fix-irq1-review.py,vga-*}`. Не заявлено воспроизведение старого hardware hang или software full через QMP; детерминированные actual guest queue tests проверили saturation/recovery.

Lead независимо сверил все136 полных raw frames Rust (120 numbered echoes), source and protocol, совпадение a1/a2 bytes/hash, scope, обе diff проверки. Review повторно подтвердил README уточнение history: до восьми последних непустых отправленных команд кроме history (existing tests [ok]), current/fixed source vs immutable historical runtime.bin, old README OS52 onward и все десять CHECKS sections unchanged. Все семь demo bins SHA256 сохранены. **Исправление принято; следующий этап OS-63 начинается от этого отдельного исправленного коммита, без изменения десяти предыдущих карточек.**
