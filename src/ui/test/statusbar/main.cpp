/****************************************************************************
VookiImageViewer - a tool for showing images.
- https://github.com/vookimedlo/vooki-image-viewer

  SPDX-FileCopyrightText: 2026 Michal Duda <github@vookimedlo.cz>
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileType: SOURCE

****************************************************************************/

#include "StatusBarTest.h"

#include "../../../util/testing.h"

int main(int argc, char *argv[])
{
    int status = 0;

    TEST::runTests<StatusBarTest>(argc, argv, &status);

    return status;
}
