<div align="center" dir="rtl">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/header-dark.png">
  <img alt="نسخ" width="420" src="images/header-light.png">
</picture>

### نص عربي سليم من ملفات PDF

</div>

<div dir="rtl">

كثير من ملفات PDF العربية تبدو سليمة على الشاشة، فإذا نسخت منها أو بحثت فيها خرج النص مكسورا.

السبب أن الملف يحفظ قائمة تقول أي حرف يمثله كل شكل مرسوم، وهذه القائمة كثيرا ما تخطئ في العربية. أما نسخ فلا يكتفي بها، بل ينظر إلى رسم الحرف نفسه، وإلى الكلمة التي يصنعها مع جيرانه. يعمل كله في جهازك، ولا يرسل شيئا.

</div>

<p align="center"><img alt="ملف واحد يستخرج نصه pdftotext مكسورا ثم يستخرجه نسخ سليما" src="images/demo.gif"></p>

<div dir="rtl">

## التثبيت

يحتاج إلى بايثون 3.10 أو أحدث.

</div>

```sh
pipx install git+https://github.com/bilarabiya/naskh
```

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

قسناه على وثائق للأمم المتحدة تنشر بصيغتي PDF ووورد، فالنص الصحيح معروف. وهذه تسعة ملفات لم يرها من قبل، فيها 118 ألف كلمة، ومتوسط ما خرج صحيحا من كلماتها:

1. نسخ: 99.5%، وأضعف ملف 96.2%.
2. qalam: ‏87.6%.
3. PDFium و arafix: ‏44.3% لكل منهما.
4. pdftotext: ‏42.8%.

ثم ستة ملفات جديدة أخرى فيها 33 ألف كلمة، فأصاب 99.6%.

## الأرقام

بعض الملفات تسجل رقما غير المرسوم، فترى في الصفحة ٤٠ وتنسخ 44. لذلك يقارن نسخ كل رقم برسمه، وإن صححه وضع بعده `[؟]` لتراجعه.

## ما لا يفعله

1. لا يقرأ الصفحات المصورة.
2. لا يضمن أن كل كلمة بلا علامة صحيحة، فالعلامات تفوتها أكثر الأخطاء الباقية.
3. لا يحفظ شكل الجداول، وقد يختلف ترتيب الحواشي والأعمدة المتجاورة.
4. هو للعربية، ولم نجربه في الفارسية والأردية.
5. كتاب من 342 صفحة يأخذ نحو دقيقة ونصف.

## في برنامجك

</div>

```python
from naskh.output import convert

pages, _ = convert("book.pdf")
for page in pages:
    print("\n".join(page))
```

<div dir="rtl">

## للمطورين

الاختبارات، ثم القياس على مجلد فيه ملفات PDF وبجانب كل منها ملف وورد بالاسم نفسه:

</div>

```sh
pip install -e .
python -m unittest discover -s tests
python measure.py folder
```

<div dir="rtl">

الحروف التي تعلمها رسمها `teach.py` من 81 خطا حرا. والتصميم وتفاصيل القياس في `docs/design.md`.

## الرخصة

رخصة GPL 3 أو أحدث. وعد الكلمات من ويكيبيديا العربية برخصة [المشاع الإبداعي، النسبة والترخيص بالمثل 4.0](https://creativecommons.org/licenses/by-sa/4.0/deed.ar). والمصادر في `naskh/SOURCES.md`.

جزء من [بالعربية](https://github.com/bilarabiya).

</div>
