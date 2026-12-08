# ROCK's stand-in for SDL 3, found where SDL's own package would be (the PIMPBOX build sets SDL3_DIR here): SDL's headers
# (zlib, PIMPBOX_SDL_INCLUDE), and our own functions in place of SDL3.dll (sdl_stand_in.c), with the console's link (link.c).
# The game and Pomme link "SDL3::SDL3" as they always did.
#
# Part of ROCK, a modified Cro-Mag Rally, under CC BY-NC-SA 4.0 as the game is: see ../../LICENSE.md and ../../NOTICE.md.
if(NOT TARGET SDL3::SDL3)
	if(NOT DEFINED PIMPBOX_SDL_INCLUDE)
		message(FATAL_ERROR "PIMPBOX_SDL_INCLUDE: where SDL 3's headers are")
	endif()
	add_library(PimpBoxSDL STATIC
		"${CMAKE_CURRENT_LIST_DIR}/../sdl_stand_in.c"
		"${CMAKE_CURRENT_LIST_DIR}/../link.c"
		"${CMAKE_CURRENT_LIST_DIR}/../pimpbox.h")
	target_include_directories(PimpBoxSDL PUBLIC "${PIMPBOX_SDL_INCLUDE}" "${CMAKE_CURRENT_LIST_DIR}/..")
	target_link_libraries(PimpBoxSDL PUBLIC opengl32)
	if(MSVC)
		target_compile_options(PimpBoxSDL PRIVATE /W4)
	endif()
	add_library(SDL3::SDL3 ALIAS PimpBoxSDL)
endif()
set(SDL3_FOUND TRUE)
