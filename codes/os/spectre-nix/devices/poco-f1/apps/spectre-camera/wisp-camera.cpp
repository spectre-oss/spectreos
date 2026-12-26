// SPDX-License-Identifier: GPL-3.0-or-later
// Private Wisp viewfinder. Use the same calibrated pipeline and still-image
// processing as Spectre Camera without creating a second application window.
#include "camera.h"
#include <QCoreApplication>
#include <QMutexLocker>
#include <QSettings>
#include <QSocketNotifier>
#include <QTransform>
#include <QtEndian>
#include <cerrno>
#include <sys/socket.h>
#include <unistd.h>

namespace {
constexpr int socketFd = STDIN_FILENO;
constexpr int maxSide = 1280;

bool writeAll(const char *data, size_t remaining) {
    while (remaining) {
        const auto count = send(socketFd, data, remaining, MSG_NOSIGNAL);
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0) return false;
        data += count;
        remaining -= size_t(count);
    }
    return true;
}

// The client requests one preview at a time. Never queue frames or expose
// the sensor through a path on disk, a public socket, or a diagnostic log.
bool writeFrame(const QImage &frame, quint32 status) {
    if (frame.isNull() || frame.width() > maxSide || frame.height() > maxSide ||
        frame.format() != QImage::Format_RGBA8888 ||
        frame.bytesPerLine() != frame.width() * 4) return false;
    char header[16] = {'S', 'C', 'M', '1'};
    qToLittleEndian<quint32>(frame.width(), header + 4);
    qToLittleEndian<quint32>(frame.height(), header + 8);
    qToLittleEndian<quint32>(status, header + 12);
    return writeAll(header, sizeof(header)) &&
           writeAll(reinterpret_cast<const char *>(frame.constBits()), frame.sizeInBytes());
}

bool privateStream() {
    sockaddr_storage address{};
    socklen_t addressSize = sizeof(address);
    int type = 0;
    socklen_t typeSize = sizeof(type);
    ucred peer{};
    socklen_t peerSize = sizeof(peer);
    timeval timeout{1, 0};
    return getpeername(socketFd, reinterpret_cast<sockaddr *>(&address), &addressSize) == 0 &&
           address.ss_family == AF_UNIX &&
           getsockopt(socketFd, SOL_SOCKET, SO_TYPE, &type, &typeSize) == 0 &&
           type == SOCK_STREAM &&
           getsockopt(socketFd, SOL_SOCKET, SO_PEERCRED, &peer, &peerSize) == 0 &&
           peer.uid == geteuid() &&
           setsockopt(socketFd, SOL_SOCKET, SO_SNDTIMEO, &timeout, sizeof(timeout)) == 0;
}
} // namespace

int main(int argc, char **argv) {
    if (argc != 1 || !privateStream()) return 2;
    QCoreApplication app(argc, argv);
    app.setApplicationName("Spectre Camera");
    app.setOrganizationName("Spectre");
    FrameStore frames;
    CameraWorker worker(frames, false);
    const auto offset = QSettings().value("camera/rotationOffset", 90).toInt();
    worker.rotationOffset = ((offset / 90 % 4) + 4) % 4 * 90;
    int rotation = 0;
    bool started = false, requested = false, ready = false, pending = false;
    quint32 notice = 0;
    QSocketNotifier input(socketFd, QSocketNotifier::Read);
    QObject::connect(&input, &QSocketNotifier::activated, &app, [&] {
        char command = 0;
        if (recv(socketFd, &command, 1, MSG_DONTWAIT) != 1) {
            app.quit();
            return;
        }
        if (command == 'P' && !requested) {
            requested = true;
            if (!started) {
                started = true;
                worker.start();
            }
        } else if (command == 'S' && ready && !pending) {
            pending = true;
            worker.captureRequested = true;
        } else if (command == 'Q') {
            app.quit();
        } else {
            app.exit(3);
        }
    });
    QObject::connect(&worker, &CameraWorker::orientationChanged, &app, [&](int value) {
        rotation = value;
    });
    QObject::connect(&worker, &CameraWorker::ready, &app, [&] { ready = true; });
    QObject::connect(&worker, &CameraWorker::saved, &app, [&] {
        pending = false;
        notice = 1;
    });
    QObject::connect(&worker, &CameraWorker::failed, &app, [&] {
        pending = false;
        notice = 2;
    });
    QObject::connect(&worker, &QThread::finished, &app, [&] { app.exit(4); });
    QObject::connect(&worker, &CameraWorker::frameAvailable, &app, [&] {
        frames.notificationPending = false;
        if (!requested) return;
        QImage image;
        {
            QMutexLocker lock(&frames.mutex);
            image = frames.image;
        }
        if (image.width() > maxSide || image.height() > maxSide)
            image = image.scaled(maxSide, maxSide, Qt::KeepAspectRatio, Qt::FastTransformation);
        const int angle = (rotation + worker.rotationOffset.load()) % 360;
        if (angle) image = image.transformed(QTransform().rotate(angle));
        if (!writeFrame(image.convertToFormat(QImage::Format_RGBA8888),
                        notice ? notice : pending ? 3 : 0)) app.exit(5);
        notice = 0;
        requested = false;
    });
    const auto result = app.exec();
    worker.requestInterruption();
    worker.wait();
    return result;
}
