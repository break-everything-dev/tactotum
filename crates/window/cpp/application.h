#pragma once

#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>

// The few things that a Qt program sets at its start and that CXX-Qt has no words for.
inline void
prepareApplication()
{
  // With its window closed, the program goes on: there is the icon next to the clock.
  QGuiApplication::setQuitOnLastWindowClosed(false);
  // So that the desktop finds our icon and name on Wayland, and puts our windows together.
  // What the tray and the window manager call us, and which entry of the menu we belong to.
  QGuiApplication::setApplicationName(QStringLiteral("Tactotum"));
  QGuiApplication::setDesktopFileName(QStringLiteral("tactotum"));

  QIcon icon;
  for (const auto size : { 16, 22, 32, 48, 128, 256 }) {
    icon.addFile(QStringLiteral(":/tactotum/assets/tactotum-%1.png").arg(size));
  }
  QGuiApplication::setWindowIcon(icon);
}
