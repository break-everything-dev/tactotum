#pragma once

#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QPixmapCache>
#include <QtQml/QQmlEngine>
#include <cstdlib>
#ifdef __GLIBC__
#include <malloc.h>
#endif

// The few things that a Qt program sets at its start and that CXX-Qt has no words for.
inline void
prepareApplication()
{
  // With its window closed, the program goes on: there is the icon next to the clock.
  QGuiApplication::setQuitOnLastWindowClosed(false);
  // So that the desktop finds our icon and name on Wayland, and puts our windows together.
  QGuiApplication::setDesktopFileName(QStringLiteral("tactotum"));

  QIcon icon;
  for (const auto size : { 16, 22, 32, 48, 128, 256 }) {
    icon.addFile(QStringLiteral(":/tactotum/assets/tactotum-%1.png").arg(size));
  }
  QGuiApplication::setWindowIcon(icon);
}

// Gives the system back what only the window needed. The C library would keep it, in case the window comes back.
inline void
giveMemoryBack(const QObject& object)
{
  QPixmapCache::clear();
  if (auto* const engine = qmlEngine(&object)) {
    engine->collectGarbage();
    engine->trimComponentCache();
  }
#ifdef __GLIBC__
  malloc_trim(0);
#endif
}
