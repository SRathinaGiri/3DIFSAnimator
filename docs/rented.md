# Rendering on a rented graphics card

`ifs-render` also runs on Linux, without a window. So a long export can be done by a faster
graphics card that you rent by the hour.

It pays for scenes with shadows, mirrors and glass, above all at large sizes. Simple scenes are
quick on any card, and there saving the video takes as long as drawing it.

## What to rent

- A machine with a graphics card made for pictures too, and a driver with **Vulkan**. Some
  machines are set up only for AI work. In a container, the setting
  `NVIDIA_DRIVER_CAPABILITIES=all` has to be there from the start.
- Linux from 2022 or newer, such as Ubuntu 22.04.
- A few processor cores, as they save the video.

## Get it ready

Download **linux-x64.tar.gz** from [Releases](https://github.com/SRathinaGiri/3DIFSAnimator/releases/latest)
and unpack it with `tar xzf`. Then:

```
sudo apt-get install libvulkan1 ffmpeg
./ifs-render --graphics-report
```

The report must name your graphics card under *Vulkan* and say that it works. If it does not, take
another machine before you copy anything to it. OpenGL may fail there, which does not matter.

One measured example: on an RTX 5090, a heavy film of 1800 frames at 3840 x 1080 took 45 minutes. In
a small size, single frames of it took 0.14 to 4 seconds there, and 12 to over 100 on a GeForce GT 710.

## Bring your project

Put these into one folder on the machine:

- The project, a `.ifs` file.
- Its song, if the scene moves to music.
- Imported models. Save the project next to them first, so that it finds them there.

Words need their fonts. Copy the font files from `C:\Windows\Fonts` to `~/.local/share/fonts` if
their licence allows it. A note tells you which ones are missing.

## Render

Try a few frames first. That shows how long the whole will take:

```
./ifs-render my-project.ifs --size 960x540 --frames 1700-1709 -o try.mp4
./ifs-render my-project.ifs --size 1920x1080 -o film.mp4
```

Should the connection break, the program would end with it, so start it within `tmux`. If it is stopped
all the same, give the same command again: finished frames stay in a folder beside the project, and
only the rest is drawn. Keep that folder if you move to another machine, with the same version of
`ifs-render`.

Several machines can share a film. Each makes a part, and the parts are joined without loss:

```
./ifs-render my-project.ifs --size 1920x1080 --frames 0-899 -o part1.mp4
./ifs-render my-project.ifs --size 1920x1080 --frames 900-1799 -o part2.mp4
printf "file part1.mp4\nfile part2.mp4\n" > parts.txt
ffmpeg -f concat -i parts.txt -c copy film.mp4
```

If a note says that no graphics card is used, stop: the processor draws, and you pay for a card that
does nothing. When you are done, copy the film back and delete your files on the machine.
