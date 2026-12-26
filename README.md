<div align="center" dir="rtl">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/header-dark.png">
  <img alt="نسخ" width="420" src="images/header-light.png">
</picture>

### نص عربي سليم من ملفات PDF

<p align="center" dir="rtl">
<a href="https://github.com/bilarabiya/naskh/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/version-dark.svg"><img alt="الإصدار" src="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/version-light.svg"></picture></a>
<a href="https://github.com/bilarabiya/naskh/actions/workflows/test.yml"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/tests-dark.svg"><img alt="الاختبارات" src="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/tests-light.svg"></picture></a>
<a href="https://github.com/bilarabiya/naskh/blob/main/LICENSE"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/license-dark.svg"><img alt="الرخصة" src="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/license-light.svg"></picture></a>
<a href="https://aur.archlinux.org/packages/naskh"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/aur-dark.svg"><img alt="AUR" src="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/aur-light.svg"></picture></a>
<a href="https://bilarabiya.github.io/projects/naskh/"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/page-dark.svg"><img alt="الشرح في الموقع" src="https://raw.githubusercontent.com/bilarabiya/.github/main/badges/naskh/page-light.svg"></picture></a>
</p>

</div>

<div dir="rtl">

كثير من ملفات PDF العربية تبدو سليمة على الشاشة، فإذا نسخت منها أو بحثت فيها خرج النص مكسورا.

السبب أن الملف يحفظ قائمة تقول أي حرف يمثله كل شكل مرسوم، وهذه القائمة كثيرا ما تخطئ في العربية. أما نسخٌ فلا يكتفي بها، بل ينظر إلى رسم الحرف نفسه، وإلى الكلمة التي يصنعها مع جيرانه. يعمل كله في جهازك، ولا يرسل شيئا.

**[استعمله الآن في متصفحك](https://bilarabiya.github.io/naskh/)**، على أي حاسوب ودون تثبيت.

</div>

<p align="center"><img alt="ملف واحد يستخرج نصه pdftotext مكسورا ثم يستخرجه نسخٌ سليما" src="images/demo.gif"></p>

<div dir="rtl">

## التثبيت

ملف واحد لا يحتاج إلى شيء معه، ويعمل على أي توزيعة لينكس. وأسهل طريق إليه [ضبط](https://github.com/bilarabiya/dabt):

</div>

```sh
dabt add pdf
```

<div dir="rtl">

أو نزّله بنفسك من [صفحة الإصدارات](https://github.com/bilarabiya/naskh/releases)، ثم:

</div>

```sh
tar xzf naskh-0.2.3-x86_64.tar.gz
mkdir -p ~/.local/bin
cp naskh/naskh ~/.local/bin/
```

<div dir="rtl">

حجمه 11 ميغابايت، وهو لأجهزة إنتل و AMD ذات 64 بت.

</div>

<div dir="rtl">

## الاستعمال

</div>

```sh
naskh book.pdf
naskh book.pdf -o book.txt
naskh book.pdf -p 10-20
naskh book.pdf --plain
```

<div dir="rtl">

يضع `[؟]` بعد كل كلمة يشك فيها، و `--plain` يحذف هذه العلامات. وإن كانت الصفحة صورة بلا نص أخبرك برقمها.

## كم يصيب

قسناه على وثائق للأمم المتحدة تُنشر بصيغتي PDF ووورد، فالنص الصحيح معروف. وهذه تسعة ملفات لم يرها من قبل، فيها 118 ألف كلمة، ومتوسط ما خرج صحيحا من كلماتها:

1. نسخ: 99.5%، وأضعف ملف 96.2%.
2. qalam: ‏87.6%.
3. PDFium و arafix: ‏44.3% لكل منهما.
4. pdftotext: ‏42.8%.

ثم ستة ملفات جديدة أخرى فيها 33 ألف كلمة، فأصاب 99.6%. هذه نتائج الإصدار الأول. ثم كتبناه من جديد في الإصدار 0.2 وقسناه على ثمانية ملفات جديدة فيها 49 ألف كلمة، فأصاب 99.9%، مثل الإصدار الأول عليها تماما.

وهذه كلها ملفات صنعها وورد. أما الملفات التي يصنعها لايبر أوفيس فكان الإصدار 0.2.0 يخطئ في كثير منها، وأصلحنا ذلك في 0.2.1. وقسناه على ملفات عربية حقيقية من الشبكة حوّلها لايبر أوفيس إلى PDF:

1. بالخطوط الشائعة، 66 ملفا: ‏98.3%، وكان 95.5%.
2. بخطي نوتو، وهما خطّا العربية في فيدورا، 38 ملفا: ‏99.3%، وكان 74.7%.

## السرعة

كتاب من 342 صفحة يخرج نصه في ثانية واحدة على حاسوب فيه 16 مسارا، وفي أربع ثوان ونصف بمسارين. وكان الإصدار الأول يأخذ دقيقة ونصفا.

## الأرقام

بعض الملفات تسجل رقما غير المرسوم، فترى في الصفحة ٤٠ وتنسخ 44. لذلك يقارن نسخٌ كل رقم برسمه، وإن صححه وضع بعده `[؟]` لتراجعه.

## ما لا يفعله

1. لا يقرأ الصفحات المصورة. ولهذه صنعنا [كشف](https://github.com/bilarabiya/kashf).
2. لا يضمن أن كل كلمة بلا علامة صحيحة، فالعلامات تفوتها أكثر الأخطاء الباقية.
3. لا يحفظ شكل الجداول، وقد يختلف ترتيب الحواشي والأعمدة المتجاورة.
4. هو للعربية، ولم نجربه في الفارسية والأردية.

## للمطورين

البناء، ثم الاختبارات، ثم القياس على مجلد فيه ملفات PDF وبجانب كل منها ملف وورد بالاسم نفسه:

</div>

```sh
cargo build --release
cargo test
python measure.py folder
```

<div dir="rtl">

الحروف التي تعلّمها رسمها `teach/shapes.py` من 81 خطّا حُرّا، ويجمعها `teach/pack.py` مع الكلمات في ملف واحد. ويبني `release.sh` الملف المنشور داخل حاوية. والتصميم وتفاصيل القياس في `docs/design.md`.

## الرخصة

رخصة GPL 3 أو أحدث. وعَدّ الكلمات من ويكيبيديا العربية برخصة [المشاع الإبداعي، النسبة والترخيص بالمثل 4.0](https://creativecommons.org/licenses/by-sa/4.0/deed.ar). والمصادر في `SOURCES.md`، ورخص المكتبات في `NOTICES.txt`.

جزء من [بالعربية](https://github.com/bilarabiya).

</div>
