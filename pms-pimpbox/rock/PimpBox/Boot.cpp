// ROCK's start: Cro-Mag Rally as the PIMPBOX's console starts it, in place of Source/Boot.cpp. No SDL (sdl_stand_in.c
// stands in for it), no window anyone sees, the data and the saves where it's told, and the console's link (link.c).
//
//   pms-rock --data <Data folder> --save <folder> --pictures <handle> [--attract] [--seed <n>] [--gl gpu|software]
//            [--atlantis] [--with-music]
//
// What each is, and what the console expects of the game, is in pms-pimpbox/LINK.md. An argument it
// doesn't know, it lets be, and the value after it too, if there is one. `--gl software` is what the console passes once the
// graphics card's OpenGL has been seen to fall over on this PC (games.rs).
//
// Dev-only, for trying on a PC that has everything what ROCK does on one that hasn't (the console passes them only when it's
// started with `--rock-dev <switch>`, which the daemon never does):
//
//   --dev-no-card              as if there were no graphics card's OpenGL: Microsoft's software one, at 320x200
//   --dev-no-fbo               as if the card's had no framebuffer objects: drawing on the hidden window's back buffer
//   --dev-no-pbo               as if it had no pixel-pack buffers: each frame read back as it's finished
//   --dev-fall card-start      falling over (exit code 0xC0000005, as a driver's crash) as the card's OpenGL starts
//   --dev-fall card            ...at the first frame drawn with the card; in software, not
//   --dev-fall any             ...at the first frame drawn, whatever with
//
// Based on Source/Boot.cpp, (C) 2025 Iliyas Jorio, part of Cro-Mag Rally (https://github.com/jorio/CroMagRally), under
// CC BY-NC-SA 4.0; changed for ROCK. Part of ROCK, a modified Cro-Mag Rally, under the same licence: see ../LICENSE.md and
// ../NOTICE.md.

#include <SDL3/SDL.h>

#include "Pomme.h"
#include "PommeInit.h"
#include "PommeFiles.h"
#include "Platform/Windows/PommeWindows.h"

#include "pimpbox.h"

#include <cwchar>
#include <string>

extern "C"
{
	#include "game.h"

	SDL_Window* gSDLWindow = nullptr;
	FSSpec gDataSpec;
	CommandLineOptions gCommandLine;
	int gCurrentAntialiasingLevel;
}

namespace
{
	struct Told
	{
		fs::path data, save;
		PimpBoxOptions options = {};
		bool hasPictures = false;
	};

	bool Number(const wchar_t* text, unsigned long long most, unsigned long long* out)
	{
		wchar_t* end = nullptr;
		unsigned long long n = std::wcstoull(text, &end, 10);
		if (!*text || *end || n > most)
			return false;
		*out = n;
		return true;
	}

	// Wide, as Windows gives it: a folder's name may have letters no code page of the user's has.
	Told ParseCommandLine(int argc, wchar_t** argv)
	{
		Told told;
		SDL_memset(&gCommandLine, 0, sizeof(gCommandLine));
		gCommandLine.vsync = 0;

		for (int i = 1; i < argc; i++)
		{
			std::wstring a = argv[i];
			const wchar_t* value = i + 1 < argc ? argv[i + 1] : nullptr;
			unsigned long long n = 0;

			if (a == L"--data" && value)				{ told.data = value; i++; }
			else if (a == L"--save" && value)			{ told.save = value; i++; }
			else if (a == L"--pictures" && value)
			{
				told.hasPictures = Number(value, UINTPTR_MAX, &n);
				told.options.pictures = (uintptr_t) n;
				i++;
			}
			else if (a == L"--seed" && value)
			{
				if (Number(value, UINT32_MAX, &n))
					gCommandLine.seed = (unsigned) n;
				i++;
			}
			else if (a == L"--gl" && value)
			{
				std::wstring how = value;
				told.options.gl = how == L"gpu" ? PIMPBOX_GL_GPU : how == L"software" ? PIMPBOX_GL_SOFTWARE : PIMPBOX_GL_EITHER;
				i++;
			}
			// Dev-only: the head of this file says what each is.
			else if (a == L"--dev-no-card")				told.options.devNoCard = true;
			else if (a == L"--dev-no-fbo")				told.options.devNoFbo = true;
			else if (a == L"--dev-no-pbo")				told.options.devNoPbo = true;
			else if (a == L"--dev-fall" && value)
			{
				std::wstring where = value;
				told.options.devFall = where == L"card-start" ? PIMPBOX_DEV_FALL_CARD_START : where == L"card" ? PIMPBOX_DEV_FALL_CARD : where == L"any" ? PIMPBOX_DEV_FALL_ANY : PIMPBOX_DEV_FALL_NEVER;
				i++;
			}
			else if (a == L"--attract")					{ gCommandLine.attract = 1; told.options.attract = true; }
			else if (a == L"--atlantis")				gCommandLine.attractAtlantis = 1;
			else if (a == L"--with-music")				gCommandLine.withMusic = 1;
			// One it doesn't know: let be, with its value, if the next word isn't another of these.
			else if (value && std::wcsncmp(value, L"--", 2) != 0)
				i++;
		}
		return told;
	}

	void Boot(int argc, wchar_t** argv)
	{
		Told told = ParseCommandLine(argc, argv);
		if (told.data.empty() || told.save.empty() || !told.hasPictures)
			throw std::runtime_error("it's started by the PIMPBOX: pms-rock --data <Data folder> --save <folder> --pictures <handle> [--attract] [--seed <n>]");

		// From here, the console hears: its pictures, and stdin.
		PimpBox_Configure(&told.options);
		if (!PimpBox_Link(told.options.pictures))
			throw std::runtime_error("no link to the console");

		// The saves (preferences, the scoreboard) go where the console says: the one folder the sandbox lets it write.
		Pomme::Platform::Windows::SetPreferencesFolder(told.save);

		// Start our "machine"
		Pomme::Init();

		// The data's where it's told, and nowhere else.
		gDataSpec = Pomme::Files::HostPathToFSSpec(told.data.lexically_normal() / "System");
		FSSpec someDataFileSpec;
		if (FSMakeFSSpec(gDataSpec.vRefNum, gDataSpec.parID, ":System:gamecontrollerdb.txt", &someDataFileSpec))
			throw std::runtime_error("its Data folder has no System\\gamecontrollerdb.txt: is it Cro-Mag Rally's Data?");

		// Load game prefs before starting
		LoadPrefs();
		gGamePrefs.antialiasingLevel = 0;
		gCurrentAntialiasingLevel = 0;

		// The hidden window, and OpenGL on it: it says which.
		gSDLWindow = SDL_CreateWindow(GAME_FULL_NAME, 640, 400, SDL_WINDOW_OPENGL);
		if (!gSDLWindow)
			throw std::runtime_error("nothing to draw with");
	}
}

int wmain(int argc, wchar_t** argv)
{
	std::string uncaught;

	try
	{
		Boot(argc, argv);
		GameMain();
	}
	catch (Pomme::QuitRequest&)
	{
		// The game's own way out: quit from its menu, or its fatal alert (which PimpBox_FellOver has heard).
	}
	catch (std::exception& ex)
	{
		uncaught = ex.what();
	}
	catch (...)
	{
		uncaught = "something it couldn't name";
	}

	if (!uncaught.empty())
		PimpBox_FellOver(uncaught.c_str());

	Pomme::Shutdown();

	return PimpBox_HasFallenOver() ? 1 : 0;
}
