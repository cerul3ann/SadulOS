# Сборка и проверка ядра

[README](../../README.md) · [Реестр](README.md)

## 1. Окружение

Рабочий каталог для всех команд — корень репозитория с Cargo.toml. На подготовленном ПК в PowerShell выполните `. .\env.ps1`. В другом окружении с установленными rustup, компоновщиком и QEMU настройте зависимости один раз.

~~~powershell
rustup toolchain install nightly --component rust-src --component llvm-tools-preview
cargo +nightly install bootimage --version 0.10.5
rustc -Vv
cargo -V
qemu-system-x86_64 --version
~~~

Файл rust-toolchain выбирает nightly. Версия компилятора может меняться. Для повторения проверенной сборки сохраните полный вывод rustc -Vv. Сохраните Cargo.lock и конфигурацию bootloader 0.9.

## 2. Проверки

~~~powershell
cargo test --lib
cargo test
git diff --check
git diff --cached --check
git diff --check (git rev-list --max-parents=0 HEAD) HEAD
~~~

Проверяйте код завершения каждой команды. Нужны модульные тесты и все четыре интеграционных набора из tests. Для изоляции сбоя используйте, например, `cargo test --test basic_boot`. Проверяйте итоговый статус Cargo. В конфигурации bootimage код завершения QEMU 33 соответствует успешному тесту.

## 3. Сборка и сохранение образа

~~~powershell
cargo bootimage
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
$image = '.\target\x86_64-blog_os\debug\bootimage-blog_os.bin'
New-Item -ItemType Directory -Force .\demo | Out-Null
Copy-Item -LiteralPath $image -Destination .\demo\kernel.bin
Get-FileHash -Path $image, '.\demo\kernel.bin' -Algorithm SHA256
~~~

Для OS-02 укажите `baseline.bin` вместо `kernel.bin` в обеих командах и сохраните эталон отдельно. Не перезаписывайте его при дальнейших проверках. Сравните хеши до запуска.

## 4. Эксперимент

В новой сессии подключите окружение. Запускайте по одной команде, закрывая предыдущее окно. Для исходной проверки OS-03 используйте имя baseline.bin.

~~~powershell
qemu-system-x86_64 -m 128M -drive "format=raw,file=demo/kernel.bin" -snapshot
qemu-system-x86_64 -m 256M -drive "format=raw,file=demo/kernel.bin" -snapshot
~~~

После подключения консоли проверьте два Enter, Backspace в начале, ввод 73 символов, неизвестную команду и 30 команд с прокруткой. В каждом запуске дважды выполните ticks с паузой и один раз mem. Запишите значения в локальный журнал. Увеличение объёма ОЗУ должно увеличить доступную память. Хеш образа между запусками одинаковый.
