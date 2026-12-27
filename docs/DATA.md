# Q9 v1.2.0 — данные и сборка

Инструкции по сборке относятся к актуальной оболочке Rust/GPUI. Разделы обучения предыдущих выпусков описывают происхождение сохранённых рабочих весов и исторические эксперименты.

Для сборки из исходного ZIP используются семь приложенных файлов data/layout.bin, data/words.bin, data/model.bin, data/ranker.bin, data/trigrams.bin, data/gate.bin и data/variants.bin. Переподготовка нужна при изменении модели или словаря.

## Сборка Windows x64

Из корня проекта в PowerShell с Rust stable 1.100, Cargo, линковщиком и Windows SDK с fxc.exe выполните

```powershell
cargo test --release --workspace --locked
cargo clippy --release --workspace --all-targets --locked -- -D warnings
.\build.ps1
.\build.ps1 -Package -Iscc 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

Сборка проверена на Windows 11 Pro x64, Rust x86_64-pc-windows-gnu с LLVM-MinGW 20261215 UCRT x64 (clang, dlltool, windres) и `$env:RUSTFLAGS="-Clink-self-contained=yes -Clinker=x86_64-w64-mingw32-clang.exe"`, Inno Setup 6.7.3. Для этой сборки GNU пути к компилятору и CARGO_TARGET_DIR должны быть без кириллицы. Сам проект и готовое приложение работают в папке с русским именем. Для MSVC нужен системный линковщик и Windows SDK. Вариант MSVC в этом прогоне не тестировался. Изменённую иконку пересобирает `powershell.exe -STA -File packaging/icon.ps1`.

В проверенной GNU-среде также установлены `CC=x86_64-w64-mingw32-clang.exe` и `AR=llvm-ar.exe`. GPUI требует 16 скомпилированных шейдеров. При наличии SDK укажите `GPUI_FXC_PATH` на fxc.exe. В локальном прогоне использован `GPUI_SHADERS_DIR` со шейдерами, собранными D3DCompile из shaders.hlsl именно gpui_renderer_d3d11 0.3.0 для vs_4_1 и ps_4_1 с оптимизацией O3. Смешивание LLVM dlltool с прежним системным линковщиком GNU в этом окружении приводило к падению при старте. Собирайте всё одним комплектом. Только тестовый стенд tests/InputTest.cs использует Framework64 и WinForms для воспроизведения внешних полей.

## Модель раскладки v1.2.0

В корне репозитория запустите `python -m pip install wordfreq==3.1.1`, затем скачайте [русские](https://downloads.tatoeba.org/exports/per_language/rus/rus_sentences_CC0.tsv.bz2) и [английские](https://downloads.tatoeba.org/exports/per_language/eng/eng_sentences_CC0.tsv.bz2) предложения Tatoeba CC0 и запустите `python tools/train_layout.py data/rus_CC0.tsv.bz2 data/eng_CC0.tsv.bz2`. Команда обновляет data/layout.bin и создаёт локальную выборку target/layout-eval.txt. Проверка выполняется командой `cargo test --release -p q9-desktop --bin Q9 layout_report -- --ignored --nocapture`. Для воспроизведения звука используйте `python tools/layout_sound.py`. Сборка использует готовые файлы.

Для повторения замера фраз укажите в Q9_LAYOUT_EVAL абсолютный путь к target/phrase-eval.txt или target/phrase-audit.txt. При обновлении выгрузок состав и результаты могут меняться. SHA-256 исходных архивов выпуска

- rus — `DD85BAFC2181DCD1119A9DA9B422786E61D67D154BE35B2262E6ABE2E539F3DA`
- eng — `5F618742CCF2485934B2F56573D6B4F61BC7A6CCC6E87E0C12DDB6A47F554CFA`

## Эксперимент 1.0.0

В отдельной рабочей копии с training_words.tsv, ru_full.txt, прежними rows.out, wordfreq и весами 0.13.1 выполнены команды:

```powershell
python tools/make_pairs.py --targets 1480000 --seed 1001
cargo run --release -p rusklm-core --example features
python tools/adapt_ranker.py --larger-pairs
```

Восемь эпох с шагом 0,00035. Из 3 255 515 синтетических и частотных пар 3 092 727 попали в обучение, 162 788 отложены по написанию. Добавлены 704 строки из адаптации с повтором 280 раз. Веса 1-й и 8-й эпох отклонены по риску ошибочных замен. Опыт не меняет S1. Подробности в QA.md.

## Подготовка данных

Скрипты читают данные из каталога data. Исходный ZIP содержит только готовые веса и таблицы. Для повторного обучения скачайте исходные данные отдельно. Для проверки последующих выгрузок сохранены SHA-256 исходных файлов. При несовпадении хеша проверьте изменение версии и переносы строк перед пересборкой.

| Файл | Происхождение | SHA-256 |
|---|---|---|
| rus_CC0.tsv.bz2 | [Tatoeba CC0](https://downloads.tatoeba.org/exports/per_language/rus/rus_sentences_CC0.tsv.bz2), 23 151 запись | dd85bafc2181dcd1119a9da9b422786e61d67d154be35b2262e6abe2e539f3da |
| russian.txt | [danakt](https://raw.githubusercontent.com/danakt/russian-words/master/russian.txt), Windows-1251 | b62a7d03c7013dfe0f3fef450d1fd59fefcff8c15e5d2067cbfdc3da095e6266 |
| ru_full.txt | [FrequencyWords](https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/ru/ru_full.txt), UTF-8 | 32dfd94138aea2667ec455dcc8512029e39bd4b8ea70b09410d569b69d511a30 |

```powershell
curl.exe -fsSL https://raw.githubusercontent.com/danakt/russian-words/master/russian.txt -o data/russian.txt
curl.exe -fsSL https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/ru/ru_full.txt -o data/ru_full.txt
python -m pip install pymorphy3 pymorphy3-dicts-ru==2.4.417150.4580142 wordfreq==3.1.1 numpy torch
python tools/morphology.py
python tools/prepare_q9.py
python tools/rusk_model.py train --corpus data/training.txt --out data/candidate --size S1 --steps 5400 --batch 32 --lr 0.004 --threads 4
python tools/verify_model.py data/candidate
```

Подготовка перезаписывает words.bin. Скрипт обучения сохраняет модель-кандидат отдельно. После проверки перенесите её model.bin в data и повторите тесты. Проверенная среда использовала Python 3.12.14, NumPy и torch 2.16.0+cpu. Инициализация с seed 0. Веса могут отличаться при смене оборудования или версий библиотек. Для распространения текущей версии используйте готовые артефакты.

Словарь MSW3 содержит блок из 255 482 ранжируемых слов с частотами и минимальный ациклический автомат ещё для 3 139 765 словоформ. Автомат принимает слова посимвольно, чтобы распознать правильную форму без размещения миллионов строк в куче. Весь файл занимает 8 265 388 байт. Формат MSW1 остаётся доступен для старых словарей. Подготовка исключает несколько распространённых ошибок и задаёт минимальный вес некоторым словам о технологиях. Корпус субтитров содержит разговорные, грубые и устаревшие выражения. Словарь требует редакторского контроля перед широкой публикацией.

Модель S1 содержит шесть слоёв, ширину 48, четыре головы, внутреннюю ширину 128 и окно в 64 символа. Используются RoPE, RMSNorm, SwiGLU и общая таблица эмбеддингов для входа и выхода. Формат MKS1 хранит знаковые 8-битные веса с шагом float32 на таблицу. Байт 10 заголовка расширяет поле внутренней ширины для S2. Исправлена разметка начала обучающей строки — BOS теперь предсказывает первую букву.

Из CC0 сгруппирована 12 761 строка, из них 12 461 обучающая. Из отложенных 300 в периодическую оценку входят первые 128. На 5400-м шаге средний loss 1,594, символьная perplexity 4,9. Сверка PyTorch и NumPy на трёх строках дала одинаковый лучший символ и расстояние L1 от 0,0025 до 0,0294. Это проверка экспорта, а не оценка точности исправления.

Контрольные суммы текущих данных

- words.bin — 820dc6c51bf349f5929cc1afc29840cc4eae8d0c55c2c5e844d2bba3e9159efd
- model.bin — cbcae9267002500d9634342d2b969a7e040b5f04218751f9b2dadbde7d4cea09

- ranker.bin — 9a7276f7b3125a772934034dd549a668848997d047dd16cda961e3c8aa53cdc0
- gate.bin — d5a9fb2e78d427c6e9862b7a883a1ecf70cc9729cbbc0098845c9c5a9b0dce66
- variants.bin — 8170d80729a6abcd05623dd06689e4aae1f71c66fedb5708f23fe1d49d1acc09
- base-ranker.bin — f3898dcbd819ef19aa86f776b6c7c6564d1c3499609d70c0d482cab7aefd56b3
- trigrams.bin — 6d742225048ae8e1308d6c349b6d3a8d1bf3d87bd38a8d5bacd8f7fe31f71fd2

## Дообучение «Штрих-1» и запятых в 0.12.0

Выполняйте в отдельной копии. Для генерации начальной матрицы нужны исходные данные из раздела подготовки, а затем первые три команды из подраздела 0.11.0 ниже. Сверьте SHA-256 pairs.f32. Для повторения новых опытов используйте готовый MSW3. Веса 0.11.0 из локального архива обучения назывались data/base-ranker.bin. Этот промежуточный файл исключён из Git. Для повторения эксперимента требуется восстановить его из прежних тренировочных артефактов. В корне должны быть распакованы исходники, включая таблицы для компиляции. Понадобятся также неизменённые кеши target/benchmark из двух вызовов benchmark_q9.py с флагом --medical и без него. Для фильтрации дубликатов gate_data.py читает только исходные фразы проверки. Каталог должен содержать только эти 11 наборов.

```powershell
curl.exe -fsSL https://huggingface.co/datasets/ai-forever/spellcheck_benchmark/resolve/3395aa540689e4393c3e18d063e73a5b99d7f047/data/MultidomainGold/train.json -o data/multi-train.json
python tools/gate_data.py
Copy-Item data/base-ranker.bin data/ranker.bin -Force
cargo run --locked --release --example decisions
python tools/train_gate.py
python tools/adapt_ranker.py
python tools/variants.py
python tools/train_comma.py
Copy-Item target/gate/adapt-8.bin data/ranker.bin -Force
cargo test --locked --workspace
.\build.ps1
python tools/benchmark_q9.py
```

Контроль SHA-256 файла multi-train.json — e9317ef8b96b050df7dc9b6d40c921aca498b7cf6e41727fcbb21683baabe7c5. Выгрузка 18.12.2026. Ссылки и авторы в NOTICE.md. Исходные фразы не входят в ZIP. По предложениям из MultidomainGold train и Tatoeba CC0 получено 192 748 выровненных позиций после фильтра длины. Повторные и встречавшиеся на проверке исходные строки пропускаются. Всего пропущено 17 документов. Разбиение по CRC32 нормализованного текста документа, внутри обучения по возможности исключаются совпадающие написания с отложенной частью. Совпадения лемм и авторов полностью не исключались.

Вызов decisions выполняет именно исходную сеть на новом словаре и выдаёт 1 631 решение с 32 признаками. Для дообучения ranker.bin из них взяты 712 строк с весом 180 и 1 863 661 строка исходной матрицы. Все 625 параметров инициализируются предыдущими весами. Новый AdamW, шаг 0,001, seed 932, 8 эпох, 4 потока CPU, PyTorch 2.16.0+cpu. На выделенной группе новых решений бинарная кросс-энтропия снизилась с 0,70545 до 0,61839. На старой синтетической проверке доля верных решений изменилась с 88,31 % до 88,02 %. В поставке используется адаптированная сеть.

Фильтр обучен отдельно на решениях исходного классификатора до адаптации. В обучении 1 060 решений, в валидации 306, в калибровке 160. Для seed 942 функция потерь на валидации у линейной модели 0,4876, у сети с 8 скрытыми нейронами 0,5142. На внутренней проверке всей цепочки при сопоставимом числе верных замен сеть с 8 нейронами дала меньше неудачных замен. Выбор варианта и порогов учитывал результаты этой проверки. Не интерпретируйте её как новый закрытый тест.

В таблице variants.bin 3 854 фонетических соответствия с одной локальной правкой, 805 пар из учебных фраз, 3 разговорные формы с пометами OpenCorpora и 416 запретов. Таблица занимает 197 938 байт. Для запятых взяты только предложения из CC0. В train_comma.py обучается регуляризованная логистическая регрессия, коэффициенты записываются в desktop/src/weights.rs. Использование пунктуации независимо от API словесной модели.

## Обучение модели «Штрих-1» в 0.11.0

После подготовки словаря выполните из корня проекта следующие команды.

```powershell
python tools/prepare_q9.py --training
python tools/make_pairs.py
cargo run --locked --release --example features
python tools/train_ranker.py --device cpu --out data/candidate-ranker.bin
```

Первая команда формирует учебный список без изменения выпускаемого words.bin. При отборе спорных несловарных написаний фильтр для обучения использует отношение частот 14, при сборке рабочего словаря более строгое 35. Скрипт make_pairs.py создаёт trigrams.bin и pairs.tsv. Для экспериментов с новым словарём используйте копию проекта. После проверки перенесите выбранный файл в data/ranker.bin и пересоберите приложение. Сверочные значения теста shtrikh_matches_export_reference зависят от экспорта и при новом обучении требуют отдельной сверки в NumPy. Для CUDA укажите --device cuda в окружении с подходящим PyTorch. Запуск Q9 от Python не зависит.

Входы получены из русского списка OpenCorpora, russian-words и частот FrequencyWords и wordfreq. Генератор портит словарные формы, меняя соседние буквы, пропуская, удваивая и переставляя символы, моделируя ошибки с гласными, мягким знаком и другими сочетаниями. Добавляет ошибочные варианты ответов и редкие исходные формы с близкими кандидатами в качестве контрпримеров. Разделение по CRC32 исходного написания исключает попадание его повторов сразу в обе части. Реальные тексты пользователя и наборы SAGE в эти скрипты не поступают. Внешние выборки использовались для анализа ошибок и выбора правил и режимов.

Получено 670 216 положительных и 1 291 258 отрицательных пар. В обучение попала 1 863 661 пара, 97 813 в проверку. На 24-й эпохе для сборки на CPU доля верных бинарных решений 88,31 %. Это классификация отдельных пар, её нельзя напрямую сравнивать с полнотой всей автозамены. Параметры оптимизации и генератор хранятся в tools, журнал хранился локально в data/cpu.log. Воспроизводимость зависит от версий библиотек. SHA-256 учебной матрицы pairs.f32 равна f9212fa2c95ac390be8e07014ad6ca9f7beeff83316b33816465d2d847820dfb.

## Эксперимент 0.10.0

Выпуск использует предыдущие веса S1. Для сравнения продолжили обучение S1 на русском корпусе Tatoeba. SHA-256 исходной выгрузки 181b90d39926bc991fb90c8cb616e09fb6f8d0157e5190d653752af0e59515e2. Выборка из 260 000 предложений дала 114 524 строки, включая 300 отложенных. Условная потеря на отложенных строках снизилась с 1,591 после первого шага до 1,386 на шаге 4200. Сверка на трёх контекстах дала одинаковые первые символы и L1 до 0,0184. Итоговый файл занимал 170 640 байт, SHA-256 7c95eb420eb8e85f5a98b49261b0298149da819fb37c2802b07370900f009574. Решение о выборе версии основано на замерах исправлений в QA.md.

После обучения базовой S1 в data/candidate выполните следующие команды в корне проекта.

```powershell
curl.exe -fsSL https://downloads.tatoeba.org/exports/per_language/rus/rus_sentences_detailed.tsv.bz2 -o data/ru_detailed.tsv.bz2
python tools/expand_corpus.py
python tools/rusk_model.py train --resume data/candidate/model.pt --size S1 --corpus data/expanded.txt --steps 4200 --batch 32 --threads 4 --lr 0.0016 --out data/adapted
Copy-Item data/words.bin data/adapted/
python tools/verify_model.py data/adapted
```

Сохраните credits.txt при смене выборки. Проверяйте условия распространения исходных материалов. Для локального ввода не требуется подключение к Tatoeba. Рассматривали также [SAGE FRED-T5 distilled](https://huggingface.co/ai-forever/sage-fredt5-distilled-95m/tree/main). Сотни мегабайт весов превышают размер всего текущего комплекта. Эту модель на процессоре не измеряли.
