# kit/common/macos_deploy.cmake: POST_BUILD deployment of Sony SDK dylibs next to camlink / camset_probe on macOS.
# Removes pre-existing dylib copies first (so Apple Silicon vnode code-signature caches never SIGKILL an in-place
# overwrite) and clears com.apple.quarantine without a shell pipeline.
if(NOT SDK_LIB OR NOT DIR)
    message(FATAL_ERROR "macos_deploy.cmake requires -DSDK_LIB=... and -DDIR=...")
endif()

file(GLOB _old_top "${DIR}/*.dylib")
file(GLOB _old_adapter "${DIR}/Contents/Frameworks/CrAdapter/*.dylib")
if(_old_top)
    file(REMOVE ${_old_top})
endif()
if(_old_adapter)
    file(REMOVE ${_old_adapter})
endif()

execute_process(
    COMMAND "${CMAKE_COMMAND}" -E copy_directory "${SDK_LIB}" "${DIR}"
    RESULT_VARIABLE _rc
)
if(NOT _rc EQUAL 0)
    message(FATAL_ERROR "Failed copying Sony SDK libraries from ${SDK_LIB} to ${DIR}")
endif()

execute_process(
    COMMAND "${CMAKE_COMMAND}" -E make_directory "${DIR}/Contents/Frameworks/CrAdapter"
    RESULT_VARIABLE _rc
)
if(NOT _rc EQUAL 0)
    message(FATAL_ERROR "Failed creating ${DIR}/Contents/Frameworks/CrAdapter")
endif()

if(EXISTS "${SDK_LIB}/CrAdapter")
    execute_process(
        COMMAND "${CMAKE_COMMAND}" -E copy_directory "${SDK_LIB}/CrAdapter" "${DIR}/Contents/Frameworks/CrAdapter"
        RESULT_VARIABLE _rc
    )
    if(NOT _rc EQUAL 0)
        message(FATAL_ERROR "Failed copying CrAdapter from ${SDK_LIB}/CrAdapter")
    endif()
endif()

file(REMOVE_RECURSE "${DIR}/CrAdapter")

if(EXISTS "/usr/bin/xattr")
    execute_process(
        COMMAND /usr/bin/xattr -dr com.apple.quarantine "${DIR}"
        RESULT_VARIABLE _xattr_rc
        OUTPUT_QUIET
        ERROR_QUIET
    )
endif()
