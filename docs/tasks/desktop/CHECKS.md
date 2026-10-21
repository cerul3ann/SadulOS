# Проверки текстового рабочего стола SadulOS

## OS-27

Исходники консоли: локальная `main`, коммит `7403f42a7d705c849ae7884d7979b48d5a43791c`. До начала изменений в рабочей копии находились только девять подготовленных документов этапа.

Среда: Windows x86_64 GNU, Rust 1.103.0-nightly (1e69bab43, LLVM 23.1.8), Cargo 1.103.0-nightly (27b02cce6), bootimage 0.10.5, QEMU 11.2.0 (v11.2.0-12142-g6a538989ad).

| Защищённый файл | SHA256 до проверки |
|---|---|
| `demo/kernel.bin` | `08F5C55A4254FF19F161603E61649C42E431B870FAD890AD4537153E025277BA` |
| `demo/baseline.bin` | `98A78D6EFA97098469CF1398F757E47EDA06DE05ED773806392D68D78457546C` |

Из корня репозитория в PowerShell:

~~~powershell
. .\env.ps1
$env:CARGO_NET_OFFLINE = 'true'
cargo test --offline --locked
qemu-system-x86_64 -m 128M -drive "format=raw,file=demo/kernel.bin" -snapshot -nic none
~~~

Полный прогон cargo test --offline --locked: код 0, 48/48 (40 библиотечных и 8 остальных, включая ожидаемые панику и переполнение стека). Прямой запуск demo/kernel.bin с 128 МиБ в QEMU: виртуальные клавиши через QMP, результат прочитан из гостевого VGA. help перечислил help echo clear about ticks mem history; echo ok вывел ok; history показала help и echo ok по порядку; mem вывела 2 области, 126431232 байта, 120 МиБ. QEMU закрыт штатно. После прогона SHA256 обоих защищённых файлов совпали со значениями выше; физическую клавиатуру не проверяли.
