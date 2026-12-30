<#
.SYNOPSIS
Make a 30-second, synchronized 2x2 review video from the full Station Vulkan capture.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Directory,
    [string]$Encoder = 'ffmpeg.exe'
)
$ErrorActionPreference = 'Stop'
$inputVideo = (Resolve-Path -LiteralPath (Join-Path $Directory 'vulkan.mp4')).Path
$outputVideo = Join-Path $Directory 'comparison.mp4'
# Read each pair in playback order, avoiding a buffer holding the whole two-minute film.
$filters=@()
$videoArgs=@()
$font="fontfile='C\:/Windows/Fonts/segoeuib.ttf'"
foreach ($i in 0..3) {
    $case=@(0,1,4,5)[$i]
    $styleName=@('Pixel Diorama','Retro Horror')[[int]($i -ge 2)]
    $color=@('0x80E4CC','0xFFAC85')[[int]($i -ge 2)]
    $res=@('320 x 180','640 x 360')[$i%2]
    foreach ($j in 0..1) {
        $videoArgs+=@('-threads','2','-ss',((15*($case+2*$j)).ToString()),'-t','15','-i',$inputVideo)
    }
    $filters+="[$(2*$i):v][$((2*$i)+1):v]concat=n=2:v=1:a=0,scale=640:360:flags=neighbor,pad=656:408:8:40:color=0x131921,drawtext=$($font):text='$styleName':fontsize=19:fontcolor=$($color):x=9:y=10,drawtext=$($font):text='$res':fontsize=17:fontcolor=white:x=w-tw-9:y=11[v$i]"
}
$filters+="[v0][v1][v2][v3]xstack=inputs=4:layout=0_0|656_0|0_408|656_408,pad=1328:888:8:64:color=0x131921,drawtext=$($font):text='RitaEngine    /    STATION':fontsize=25:fontcolor=white:x=16:y=19,drawtext=$($font):text='ORTHOGRAPHIC     01 / 02':fontsize=20:fontcolor=0xB2C6D9:x=w-tw-16:y=23:enable='lt(n,360)',drawtext=$($font):text='PERSPECTIVE     02 / 02':fontsize=20:fontcolor=0xB2C6D9:x=w-tw-16:y=23:enable='gte(n,360)'[out]"
& $encoder -v error -nostdin -n @videoArgs -filter_complex ($filters -join ';') -map '[out]' -an -c:v libx264 -threads 6 -crf 17 -preset medium -pix_fmt yuv420p -movflags +faststart $outputVideo
if ($LASTEXITCODE) { throw "Station comparison failed ($LASTEXITCODE)" }
