import re
import sys
from pathlib import Path

NAMES = """
alarm=alarm-clock align-c=text-align-center arrow=move-up-right back=arrow-left bold=bold book=notebook bookmark=bookmark box=box bulb=lightbulb
calc=calculator calendar=calendar chat=message-circle check=check checks=list-checks circle=circle clip=paperclip clock=clock code=code copy=copy
dice=dices down=chevron-down download=download draw=pencil eraser=eraser eye=eye file=file-text fire=flame flag=flag flask=flask-conical folder=folder
folderplus=folder-plus formula=sigma gear=settings globe=globe graph=waypoints hand=hand hash=hash heading=heading heart=heart help=circle-question-mark
history=history home=house image=image import=folder-open info=info italic=italic lasso=lasso leaf=leaf left=chevron-left line=minus link=link
list=list lock=lock marker=highlighter max=square menu=menu min=minus minus=minus more=ellipsis music=music numbers=list-ordered page=file
pages=files palette=palette pdf=file-type pen=pen-tool person=user pin=pin plug=plug plus=plus print=printer quote=text-quote
rect=square redo=redo-2 rename=pencil-line restore=copy right=chevron-right school=graduation-cap search=search select=mouse-pointer-2
shapes=shapes side=panel-left star=star starred=star strike=strikethrough sun=sun moon=moon table=table tag=tag target=crosshair task=square-check
template=layout-template text=type trash=trash-2 triangle=triangle under=underline undo=undo-2 unlock=lock-open up=chevron-up warn=triangle-alert
work=briefcase x=x zoom=zoom-in fit=maximize columns=between-vertical-start rows=between-horizontal-start clear=remove-formatting outline=list-tree
backlink=file-symlink keyboard=keyboard paper=grid-3x3 ruled=align-justify dots=grip key=key-round front=bring-to-front behind=send-to-back
sync=refresh-cw plane=plane sport=dumbbell atom=atom language=languages on=arrow-right doc=file-text codebox=square-code
raise=superscript lower=subscript ink=baseline split=columns-2 fold=list-collapse contents=table-of-contents note=message-square-text
cards=layers mic=mic ruler=ruler setsquare=triangle-right bell=bell play=play pause=pause stop=circle-stop diagram=workflow font=a-large-small
reads=scan-text twin=book-open
"""

source, target = Path(sys.argv[1]), Path(__file__).resolve().parent.parent / "crates/app/assets/icons"
missing = []
for pair in NAMES.split():
    name, lucide = pair.split("=")
    file = source / f"{lucide}.svg"
    if not file.exists():
        missing.append(lucide)
        continue
    text = file.read_text(encoding="utf-8")
    body = re.sub(r"\s+", " ", re.search(r"<svg.*?>(.*)</svg>", text, re.S).group(1)).strip().replace(" />", "/>").replace("> <", "><")
    head = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">'
    head = head.replace('fill="none"', 'fill="black"') if name == "starred" else head
    (target / f"{name}.svg").write_text(f"{head}{body}</svg>\n", encoding="utf-8", newline="\n")
print("fehlt:", missing)
