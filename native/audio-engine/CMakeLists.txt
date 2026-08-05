cmake_minimum_required(VERSION 3.25)

project(amp_audio_engine LANGUAGES C CXX)

option(AMP_AUDIO_ENGINE_BUILD_TESTS "Build the native audio-engine tests" ON)

add_library(amp_audio_engine STATIC
  src/audio_engine_v1.cpp
)

target_compile_features(amp_audio_engine PUBLIC cxx_std_20)
set_target_properties(amp_audio_engine PROPERTIES
  CXX_EXTENSIONS OFF
  POSITION_INDEPENDENT_CODE ON
)

target_include_directories(amp_audio_engine
  PUBLIC
    "$<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>"
)

if(MSVC)
  target_compile_options(amp_audio_engine PRIVATE /W4 /WX /permissive- /EHsc)
else()
  target_compile_options(amp_audio_engine PRIVATE
    -Wall -Wextra -Wpedantic -Werror
  )
endif()

if(AMP_AUDIO_ENGINE_BUILD_TESTS)
  enable_testing()

  add_library(amp_audio_engine_c_header_smoke OBJECT
    tests/c_header_smoke.c
  )
  target_include_directories(amp_audio_engine_c_header_smoke PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/include"
  )

  add_executable(amp_audio_engine_tests
    tests/audio_engine_v1_tests.cpp
  )
  target_link_libraries(amp_audio_engine_tests PRIVATE amp_audio_engine)
  target_compile_features(amp_audio_engine_tests PRIVATE cxx_std_20)
  set_target_properties(amp_audio_engine_tests PROPERTIES CXX_EXTENSIONS OFF)

  if(MSVC)
    target_compile_options(amp_audio_engine_c_header_smoke PRIVATE /W4 /WX)
    target_compile_options(amp_audio_engine_tests PRIVATE /W4 /WX /permissive- /EHsc)
  else()
    target_compile_options(amp_audio_engine_c_header_smoke PRIVATE
      -Wall -Wextra -Wpedantic -Werror
    )
    target_compile_options(amp_audio_engine_tests PRIVATE
      -Wall -Wextra -Wpedantic -Werror
    )
  endif()

  add_test(NAME amp_audio_engine_v1 COMMAND amp_audio_engine_tests)
endif()
