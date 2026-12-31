#############################################################################
# VookiImageViewer - a tool for showing images.
# - https://github.com/vookimedlo/vooki-image-viewer
#
# SPDX-FileCopyrightText: 2026 Michal Duda <github@vookimedlo.cz>
# SPDX-License-Identifier: GPL-3.0-or-later
# SPDX-FileType: SOURCE
#############################################################################

# Adds the version information (product, version, author) to the executable or library.
#
# It is intended only for the binaries built from the sources of this project. The 3rd-party
# ones, e.g. KDE image plugins, have to stay without it.
#
function(ADD_VERSION_INFO target description)
    GET_TARGET_PROPERTY(TARGET_TYPE ${target} TYPE)
    if (TARGET_TYPE STREQUAL "EXECUTABLE")
        SET(VERSION_RC_FILE_TYPE "VFT_APP")
        SET(VERSION_RC_FILE_NAME "${target}.exe")
    else ()
        SET(VERSION_RC_FILE_TYPE "VFT_DLL")
        SET(VERSION_RC_FILE_NAME "${target}.dll")
    endif ()

    # Only four 16-bit numbers are allowed here, e.g. 2026,12,31,0. The leading zeros have to be
    # removed, they would be understood as octal numbers.
    #
    if (VERSION MATCHES "^([0-9]+)\\.([0-9]+)\\.([0-9]+)")
        SET(VERSION_RC_NUMBERS "${CMAKE_MATCH_1},${CMAKE_MATCH_2},${CMAKE_MATCH_3},0")
        STRING(REGEX REPLACE ",0+([0-9])" ",\\1" VERSION_RC_NUMBERS "${VERSION_RC_NUMBERS}")
    else ()
        SET(VERSION_RC_NUMBERS "0,0,0,0")
    endif ()

    SET(VERSION_RC_TARGET "${target}")
    SET(VERSION_RC_DESCRIPTION "${description}")
    SET(VERSION_RC "${CMAKE_CURRENT_BINARY_DIR}/${target}_version.rc")
    CONFIGURE_FILE("${CMAKE_CURRENT_SOURCE_DIR}/platform/windows/support/version.rc.in" "${VERSION_RC}" @ONLY)
    TARGET_SOURCES(${target} PRIVATE "${VERSION_RC}")
endfunction()
