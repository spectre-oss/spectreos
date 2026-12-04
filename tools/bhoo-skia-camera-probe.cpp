// Reproduce the combined camera rotation fixture in libbhoo/src/projective.rs.
// From the repository root, with the local Skia checkout:
// g++ -std=c++20 -DSK_RELEASE -ffunction-sections -fdata-sections -I context/skia \
//   tools/bhoo-skia-camera-probe.cpp context/skia/src/utils/SkCamera.cpp \
//   context/skia/src/core/SkM44.cpp context/skia/src/core/SkMatrix.cpp \
//   -Wl,--gc-sections -o /tmp/bhoo-skia-camera-probe
// /tmp/bhoo-skia-camera-probe
#include "include/utils/SkCamera.h"
#include <cstdio>

int main() {
    Sk3DView view;
    view.rotateX(31);
    view.rotateY(23);
    view.rotateZ(-19);
    SkMatrix matrix;
    view.getMatrix(&matrix);
    for (int i = 0; i < 9; ++i) std::printf("%.9g%c", matrix[i], i == 8 ? '\n' : ' ');
    // Follow Android RenderProperties' 3D transform composition, including
    // a noncentral pivot, nonuniform scaling and translation.
    SkMatrix result;
    result.setScale(1.3f, 0.7f, 37, 61);
    matrix.preTranslate(-37, -61);
    matrix.postTranslate(45, 56);
    result.postConcat(matrix);
    for (int i = 0; i < 9; ++i) std::printf("%.9g%c", result[i], i == 8 ? '\n' : ' ');
#ifdef SK_BUILD_FOR_ANDROID_FRAMEWORK
    // At zero distance Skia's normalized camera matrix is non-finite.
    Sk3DView zero;
    zero.setCameraLocation(0, 0, 0);
    zero.rotateY(60);
    zero.getMatrix(&matrix);
    for (int i = 0; i < 9; ++i) std::printf("%.9g%c", matrix[i], i == 8 ? '\n' : ' ');
#endif
}
