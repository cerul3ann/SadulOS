# Задачи первой версии

[Этап 5 · Многозадачность OS-53–62](runtime/README.md) · [Этап 6 · Редактор OS-63–69](editor/README.md) · [Этап 7 · Файловый менеджер OS-70–77](file-manager/README.md)

[Этап 3 · Системные команды OS-35–44](terminal/README.md) · [Этап 4 · RAMFS OS-45–52](ramfs/README.md)

[Проект](../../README.md) · [Порядок работы](IMPLEMENTATION_GUIDE.md) · [Контрольные точки](EXECUTION_SCHEME.md) · [Проверки в QEMU](KERNEL_QUALITY_GATE.md)

[Устройство ядра](KERNEL_BASELINE.md) · [Интерфейсы](CONTRACT_WORKFLOW.md) · [Выпуск](RELEASE_ROADMAP.md) · [Рабочий стол OS-27–34](desktop/README.md)

Ниже — исторический реестр OS-01–26: 25 обязательных задач (P0) и одна дополнительная (P1). У каждой карточки есть входные условия, границы работы и наблюдаемый результат. Для OS-01–26 статус меняется здесь, для последующих этапов — в их собственных реестрах по ссылкам выше. Ссылку на коммит или протокол добавляйте в последнюю колонку. После OS-62 отдельное [исправление по аудиту IRQ1](runtime/CHECKS.md#fix-irq1) относится к текущим исходникам, не перезаписывает исторические выпуски и не добавляет карточку к OS-53–77.

`TODO` → `IN PROGRESS` → `REVIEW` → `DONE`. Для препятствия используйте `BLOCKED` с причиной, для пропуска OS-20 — `SKIPPED`.

## 0. Исходная сборка

| Карточка | Приоритет | Зависит от | Статус | Результат |
|---|---|---|---|---|
| [OS-01 · Проверить среду сборки](OS-01_ENVIRONMENT.md) | P0 | — | DONE | [Среда](KERNEL_QUALITY_GATE.md#1-окружение) |
| [OS-02 · Собрать исходный образ](OS-02_BASELINE.md) | P0 | OS-01 | DONE | [Сборка](KERNEL_QUALITY_GATE.md#3-сборка-и-сохранение-образа) |
| [OS-03 · Проверить загрузку и клавиатуру](OS-03_BOOT.md) | P0 | OS-02 | DONE | [Загрузка](../../src/main.rs) |
| [OS-04 · Зафиксировать исходные тесты](OS-04_BASE_TESTS.md) | P0 | OS-03 | DONE | [Тесты](../../tests/) |

## 1. Таймер

| Карточка | Приоритет | Зависит от | Статус | Результат |
|---|---|---|---|---|
| [OS-05 · Реализовать счётчик тиков](OS-05_TICK_COUNTER.md) | P0 | OS-04 | DONE | [tick_counter_advances_once_per_increment](../../src/interrupts.rs) |
| [OS-06 · Убрать вывод из IRQ0](OS-06_TIMER_IRQ.md) | P0 | OS-05 | DONE | [IRQ0](../../src/interrupts.rs) |

## 2. Строка ввода

| Карточка | Приоритет | Зависит от | Статус | Результат |
|---|---|---|---|---|
| [OS-07 · Ограничить строку ввода](OS-07_LINE_BUFFER.md) | P0 | OS-06 | DONE | [Line tests](../../src/shell.rs) |
| [OS-08 · Реализовать удаление и сброс строки](OS-08_LINE_EDIT.md) | P0 | OS-07 | DONE | [Line editing tests](../../src/shell.rs) |
| [OS-09 · Разобрать команду и аргумент](console/OS-09_PARSER.md) | P0 | OS-08 | DONE | [Parser tests](../../src/shell.rs) |

## 3. Консоль

| Карточка | Приоритет | Зависит от | Статус | Результат |
|---|---|---|---|---|
| [OS-10 · Добавить стирание символа и очистку VGA](console/OS-10_VGA_EDIT.md) | P0 | OS-09 | DONE | [VGA tests](../../src/vga_buffer.rs) |
| [OS-11 · Оформить заголовок и приглашение](console/OS-11_PROMPT.md) | P0 | OS-10 | DONE | [Prompt test](../../src/vga_buffer.rs), [banner test](../../src/shell.rs) |
| [OS-12 · Связать редактор с выводом](console/OS-12_SHELL_INPUT.md) | P0 | OS-11 | DONE | [Shell input tests](../../src/shell.rs) |
| [OS-13 · Подключить асинхронный ввод](console/OS-13_KEYBOARD.md) | P0 | OS-12 | DONE | [Обработка ввода](../../src/task/keyboard.rs) |
| [OS-14 · Добавить базовые команды](console/OS-14_COMMANDS.md) | P0 | OS-13 | DONE | [Команды](../../src/shell.rs) |
| [OS-15 · Проверить консоль под нагрузкой](console/OS-15_SHELL_CHECK.md) | P0 | OS-14 | DONE | [Проверка консоли](KERNEL_QUALITY_GATE.md#4-эксперимент) |

## 4. Диагностика

| Карточка | Приоритет | Зависит от | Статус | Результат |
|---|---|---|---|---|
| [OS-16 · Посчитать доступные области памяти](diagnostics/OS-16_MEMORY_STATS.md) | P0 | OS-15 | DONE | [Memory stats tests](../../src/stats.rs) |
| [OS-17 · Вывести число прерываний](diagnostics/OS-17_TICKS.md) | P0 | OS-06, OS-15 | DONE | [Счётчик IRQ0](../../src/interrupts.rs) |
| [OS-18 · Показать карту памяти при загрузке](diagnostics/OS-18_MEM_COMMAND.md) | P0 | OS-16, OS-17 | DONE | [Расчёт памяти](../../src/stats.rs) |
| [OS-19 · Сравнить 128 и 256 МиБ](diagnostics/OS-19_MEM_EXPERIMENT.md) | P0 | OS-18 | DONE | [Эксперимент](KERNEL_QUALITY_GATE.md#4-эксперимент) |

## 5. Выпуск

| Карточка | Приоритет | Зависит от | Статус | Результат |
|---|---|---|---|---|
| [OS-20 · Добавить историю последних восьми команд](console/OS-20_HISTORY.md) | P1 | OS-19 | DONE | [История команд](../../src/shell.rs) |
| [OS-21 · Проверить итоговую версию](validation/OS-21_REGRESSION.md) | P0 | OS-19 | DONE | [Регрессия](KERNEL_QUALITY_GATE.md#2-проверки) |
| [OS-22 · Зафиксировать демонстрационный образ](validation/OS-22_IMAGE.md) | P0 | OS-21 | DONE | [Проверка образа](KERNEL_QUALITY_GATE.md#3-сборка-и-сохранение-образа) |
| [OS-23 · Проверить запуск без пересборки](validation/OS-23_OFFLINE.md) | P0 | OS-22 | DONE | [Запуск](KERNEL_QUALITY_GATE.md#4-эксперимент) |
| [OS-24 · Описать сборку и результаты](release/OS-24_REPORT.md) | P0 | OS-23 | DONE | [README](../../README.md#сборка-из-исходников) · [Эксперимент](KERNEL_QUALITY_GATE.md#4-эксперимент) |
| [OS-25 · Провести две репетиции защиты](release/OS-25_REHEARSAL.md) | P0 | OS-24 | DONE | [Сценарий](RELEASE_ROADMAP.md) |
| [OS-26 · Проверить комплект сдачи](release/OS-26_DELIVERY.md) | P0 | OS-25 | DONE | [Комплект сдачи](RELEASE_ROADMAP.md) |
