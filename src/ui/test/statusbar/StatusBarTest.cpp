/****************************************************************************
VookiImageViewer - a tool for showing images.
- https://github.com/vookimedlo/vooki-image-viewer

  SPDX-FileCopyrightText: 2026 Michal Duda <github@vookimedlo.cz>
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileType: SOURCE

****************************************************************************/

#include "StatusBarTest.h"
#include "../../StatusBar.h"
#include <QCoreApplication>
#include <QLabel>
#include <QTest>
#include <QTranslator>

namespace
{
    // Translates only the texts belonging to the StatusBar context
    class PrefixTranslator final : public QTranslator
    {
    public:
        [[nodiscard]] QString translate(const char *context, const char *sourceText, const char *, int) const override
        {
            return qstrcmp(context, "StatusBar") == 0 ? QString("translated ") + sourceText : QString();
        }

        [[nodiscard]] bool isEmpty() const override
        {
            return false;
        }
    };

    QStringList toolTips(const StatusBar &statusBar)
    {
        QStringList result;
        for (const auto *const label : statusBar.findChildren<QLabel *>())
            if (!label->toolTip().isEmpty())
                result << label->toolTip();
        result.sort();
        return result;
    }
}

void StatusBarTest::toolTipsFollowLanguage() const
{
    const QStringList original{ "Image dimensions", "Image size", "Zoom" };
    const QStringList translated{ "translated Image dimensions", "translated Image size", "translated Zoom" };

    const StatusBar statusBar;
    QCOMPARE(toolTips(statusBar), original);

    PrefixTranslator translator;
    QVERIFY(QCoreApplication::installTranslator(&translator));
    QCoreApplication::processEvents();
    QCOMPARE(toolTips(statusBar), translated);

    QVERIFY(QCoreApplication::removeTranslator(&translator));
    QCoreApplication::processEvents();
    QCOMPARE(toolTips(statusBar), original);
}
