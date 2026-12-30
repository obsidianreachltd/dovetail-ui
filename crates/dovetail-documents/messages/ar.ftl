untitled = بلا عنوان
window-title = { $name } - { $app }
window-title-unsaved = { $name }* - { $app }

command-new = جديد
command-open = فتح...
command-save = حفظ
command-save-as = حفظ باسم...

open-title = فتح { $kind }
save-title = حفظ { $kind }
filter-kind = ملفات { $kind }
filter-all = كل الملفات

unsaved-title = تغييرات غير محفوظة
unsaved-new = هل تريد حفظ التغييرات في { $name } قبل بدء مستند جديد؟
unsaved-open = هل تريد حفظ التغييرات في { $name } قبل فتح مستند آخر؟
unsaved-open-file = هل تريد حفظ التغييرات في { $name } قبل فتح { $other }؟
unsaved-close = هل تريد حفظ التغييرات في { $name } قبل الإغلاق؟

save = حفظ
dont-save = عدم الحفظ
cancel = إلغاء الأمر
open = فتح
choose = اختيار
ok = موافق

failed-title = حدث خطأ ما
error-save = تعذّر حفظ الملف.
error-open = تعذّر فتح الملف.
error-read = تعذّرت قراءة الملف.
error-recover = تعذّر استرداد العمل.

recover-title = استرداد العمل غير المحفوظ
recover-now = لم يُحفظ { $name } عندما توقف البرنامج منذ أقل من دقيقة. هل تريد استرداد العمل؟
recover-minutes = { $minutes ->
    [zero] لم يُحفظ { $name } عندما توقف البرنامج منذ { $minutes } دقيقة. هل تريد استرداد العمل؟
    [one] لم يُحفظ { $name } عندما توقف البرنامج منذ دقيقة. هل تريد استرداد العمل؟
    [two] لم يُحفظ { $name } عندما توقف البرنامج منذ دقيقتين. هل تريد استرداد العمل؟
    [few] لم يُحفظ { $name } عندما توقف البرنامج منذ { $minutes } دقائق. هل تريد استرداد العمل؟
    [many] لم يُحفظ { $name } عندما توقف البرنامج منذ { $minutes } دقيقة. هل تريد استرداد العمل؟
   *[other] لم يُحفظ { $name } عندما توقف البرنامج منذ { $minutes } دقيقة. هل تريد استرداد العمل؟
}
recover-hours = { $hours ->
    [zero] لم يُحفظ { $name } عندما توقف البرنامج منذ { $hours } ساعة. هل تريد استرداد العمل؟
    [one] لم يُحفظ { $name } عندما توقف البرنامج منذ ساعة. هل تريد استرداد العمل؟
    [two] لم يُحفظ { $name } عندما توقف البرنامج منذ ساعتين. هل تريد استرداد العمل؟
    [few] لم يُحفظ { $name } عندما توقف البرنامج منذ { $hours } ساعات. هل تريد استرداد العمل؟
    [many] لم يُحفظ { $name } عندما توقف البرنامج منذ { $hours } ساعة. هل تريد استرداد العمل؟
   *[other] لم يُحفظ { $name } عندما توقف البرنامج منذ { $hours } ساعة. هل تريد استرداد العمل؟
}
recover = استرداد
discard = تجاهل

files-in = الملفات في { $folder }
no-files = لا توجد ملفات هنا.
file-field = الملف
folders-in = المجلدات في { $folder }
no-folders = لا توجد مجلدات هنا.
folder-field = المجلد

progress-line = { $message } ({ $percent })

recent-none = لا توجد ملفات حديثة
recent-file = { $number } { $name }
    .label = { $name }، في { $folder }
recent-missing = { $number } { $name } (مفقود)
    .label = { $name }، في { $folder }، مفقود
recent-clear = مسح القائمة
