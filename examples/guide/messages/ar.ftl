vegetable = خضار
herb = عشب
fruit = فاكهة
flower = زهرة

# guide: count
plant-count = { $count ->
    [0] لا نباتات بعد
    [one] نبتة واحدة
    [two] نبتتان
    [few] { $count } نباتات
    [many] { $count } نبتة
   *[other] { $count } نبتة
}
# guide: end

plant-name = اسم النبتة
new-plant = نبتة جديدة

plants = النباتات
plan-panel = المخطط
details = التفاصيل
choose-hint = اختر نبتة لتراها هنا.

name = الاسم
kind = النوع
spacing = التباعد
spacing-cm = { $spacing } سم
spacing-in = { $spacing } بوصة
spacing-label = التباعد بالسنتيمتر
spacing-tip = المسافة بين النباتات عند زراعتها
perennial = تنمو من جديد كل عام
across = البعد الأفقي بالسنتيمتر
down = البعد الرأسي بالسنتيمتر

add-plant = إضافة نبتة
duplicate-plant = تكرار النبتة
remove-plant = إزالة النبتة
copy-plant = نسخ النبتة
paste-plant = لصق النبتة
export-csv = تصدير بتنسيق CSV...
export-csv-title = تصدير بتنسيق CSV
csv-files = ملفات CSV
csv-header = الاسم,النوع,التباعد (سم),تعود كل عام
yes = نعم
no = لا
exported = تم تصدير { $name }
export-failed = تعذر تصدير { $name }: { $error }
no-file-dialog = لا يوجد مربع حوار للملفات هنا.
plant-menu = قائمة النبتة
status-bar = شريط الحالة
centimetres = سنتيمتر
inches = بوصة
settings = الإعدادات…
menu-file = ملف
menu-edit = تحرير
menu-plant = نبتة
menu-view = عرض

step-add = إضافة { $name }
step-duplicate = تكرار { $name }
step-remove = إزالة النبتة
step-rename = إعادة التسمية
step-kind = تغيير النوع
step-spacing = تغيير التباعد
step-perennial = تغيير النمو كل عام
step-move = نقل النبتة
step-reorder = نقل النباتات
step-paste = لصق النبتة

plan = { $count ->
    [0] مخطط الحديقة: لا نباتات بعد
    [one] مخطط الحديقة: نبتة واحدة
    [two] مخطط الحديقة: نبتتان
    [few] مخطط الحديقة: { $count } نباتات
    [many] مخطط الحديقة: { $count } نبتة
   *[other] مخطط الحديقة: { $count } نبتة
}
plan-chosen = { $plan }. النبتة المختارة { $name }، على بعد { $x } أفقيًا و{ $y } رأسيًا
plan-help = تنقل مفاتيح الأسهم النبتة المختارة، ومع Shift تنقلها مسافة أقل. يكبّر مفتاح الجمع ويصغّر مفتاح الطرح، ويعرض 0 الحوض كله، ويلغي Escape الاختيار.

settings-title = الإعدادات
theme = المظهر
theme-system = النظام
theme-light = فاتح
theme-dark = داكن
done = تم
command = الأمر
shortcut-now = الاختصار: { $keys }
shortcut-none = لا يوجد
new-shortcut = اختصار جديد
set-shortcut = تعيين
reset-shortcut = إعادة التعيين
shortcut-taken = { $keys } هو اختصار { $command } بالفعل

garden = حديقة
not-text = الملف ليس نصًا
not-a-garden = هذا ليس ملف حديقة
not-a-plant = السطر { $line } ليس نبتة

# فحص المسافات.
check-spacing = فحص المسافات
checking-spacing = جارٍ فحص المسافات
spacing-title = المسافات
spacing-fine = لا توجد نباتات متقاربة جدًا.
spacing-pair = { $first } و{ $second }
spacing-crowded = متقاربة جدًا: { $pairs }.
spacing-failed = توقف الفحص بسبب خطأ.
ok = حسنًا
