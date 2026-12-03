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
spacing-label = التباعد بالسنتيمتر
perennial = تنمو من جديد كل عام
across = البعد الأفقي بالسنتيمتر
down = البعد الرأسي بالسنتيمتر

add-plant = إضافة نبتة
duplicate-plant = تكرار النبتة
remove-plant = إزالة النبتة
settings = الإعدادات…
menu-file = ملف
menu-edit = تحرير
menu-plant = نبتة

step-add = إضافة { $name }
step-duplicate = تكرار { $name }
step-remove = إزالة النبتة
step-rename = إعادة التسمية
step-kind = تغيير النوع
step-spacing = تغيير التباعد
step-perennial = تغيير النمو كل عام
step-move = نقل النبتة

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

garden = حديقة
not-text = الملف ليس نصًا
not-a-garden = هذا ليس ملف حديقة
not-a-plant = السطر { $line } ليس نبتة
