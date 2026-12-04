# Webdebug device frames

Each viewport option can specify a `data-device-profile`. Register its module
in [device-frames.js](device-frames.js). Use portrait display coordinates and
give the profile the screen size, corner radius, and frame insets. A profile
without frame geometry uses the generic debugger frame. The
[Pixel 4a profile](pixel-4a/profile.js) is a placeholder.

The frame path draws the black bezel around the live canvas. A cutout profile
can define its bounds, portrait safe inset, and the top-edge segment for the
display opening. The optional indicator uses its center and diameter in the
same coordinate system. The frame, notch, and indicator rotate together in
landscape. The hardware overlay leaves input to the canvas. The debugger
starts with USB disconnected. The **USB connected** toolbar checkbox simulates
a cable connection and lights the indicator on profiles that have one.

The [Poco F1 profile](poco-f1/profile.js) uses a 400 × 832 logical display.
Its notch and bezel were calibrated from the device owner's photos. The
[standalone notch SVG](poco-f1/notch.svg) uses the same trace. The 32 logical
pixel top safe inset corresponds to the 86 physical pixel inset in the
[LineageOS device overlay](https://github.com/LineageOS/android_device_xiaomi_beryllium/blob/9fb6c90a9f72275c7b889854c6fd4b267090d6e4/overlay/frameworks/base/core/res/res/values/config.xml#L679-L692).
