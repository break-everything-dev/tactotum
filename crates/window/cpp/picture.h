#pragma once

#include <QtGui/QImage>
#include <QtGui/QPaintDevice>
#include <QtGui/QPainter>

// Draws a picture into a rectangle of this size. A picture that is much larger is made smaller with care first:
// the painter alone would leave out pixels, and small letters would fall to pieces.
inline void
drawFitted(QPainter* painter, const QImage& image, double width, double height)
{
  const auto ratio = painter->device()->devicePixelRatio();
  const QSize wanted(qRound(width * ratio), qRound(height * ratio));
  painter->setRenderHint(QPainter::SmoothPixmapTransform);
  const bool larger = image.width() > wanted.width() * 1.4;
  const auto fitted =
    larger && !wanted.isEmpty()
      ? image.scaled(wanted, Qt::IgnoreAspectRatio, Qt::SmoothTransformation)
      : image;
  painter->drawImage(QRectF(0, 0, width, height), fitted);
}
