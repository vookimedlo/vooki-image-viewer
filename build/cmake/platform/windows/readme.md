Windows Build Environment
=========================

Expected tools
--------------

-   Qt 6.12.0 (msvc2022_64) with the Qt Image Formats module
-   CMake 4.2 or newer
-   Visual Studio 2026 Community Edition with the _Desktop development with C++_ workload
-   Git
-   NASM in `PATH` (optional, enables SIMD in libjpeg-turbo)
-   WiX 7 with the `WixToolset.UI.wixext` extension (only for packaging)

Expected environment variables
------------------------------

| Environment Variable  | Value                    |
|-----------------------|--------------------------|
| QTDIR                 | c:\Qt\6.12.0\msvc2022_64 |


Compilation
-----------
Run the following commands from the repository root in the _x64 Native Tools Command Prompt for VS 2026_.

Set the Qt location:

```bat
set CMAKE_PREFIX_PATH=%QTDIR%
```

Build the 3rd-party dependencies. This is needed only once, or when their versions change:

```bat
cmake -DBUILD_DEPENDENCIES=ON -A x64 -G "Visual Studio 18 2026" -S . -B build/build-vs2026 -Wno-dev
cmake --build build/build-vs2026 --config Release
```

Build the application in the same build directory:

```bat
cmake -DBUILD_DEPENDENCIES=OFF -A x64 -G "Visual Studio 18 2026" -S . -B build/build-vs2026 -Wno-dev -DINSTALL_SYSTEM_RUNTIME=1
cmake --build build/build-vs2026 --config Release
```

Check the _build/build-vs2026/build/cmake/Release_ directory for output.

The intermediate files of the dependencies are stored in _c:\\_tmp_, which is shared by all build directories.
Delete it before building the dependencies into a different build directory.

Packaging
---------

```bat
cmake --build build/build-vs2026 --config Release --target package
```

Check the _build/build-vs2026_ directory for the resulting packages.
