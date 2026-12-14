// Light strips are drawn in diagonal coordinates, then textured at display resolution.
const canvas = document.querySelector('canvas');
canvas.width = 2000;
canvas.height = 1200;
const ctx = canvas.getContext('2d');
ctx.scale(1.25, 1.25);
ctx.translate(800, 370);
ctx.rotate(Math.PI / 4);
const blades = [
  [-880, -410, 125, 920], [-700, -294, 80, 1100], [-440, -212, 177, 1150],
  [-200, -122, 130, 960], [-830, 84, 186, 1450], [-760, 201, 105, 1210],
  [-660, 282, 170, 1240], [-410, 430, 52, 970]
];
for (const [x,y,width,length] of blades) {
  const light = ctx.createLinearGradient(0,y,0,y+width);
  for (const [stop,color] of [[0,'#ffb5b7'],[.012,'#ff3950'],[.09,'#ff122f'],[.36,'#ac001c'],[.79,'#320311'],[1,'#08080c']]) {
    light.addColorStop(stop,color);
  }
  ctx.fillStyle = light;
  ctx.shadowColor = '#ff0029';
  ctx.shadowBlur = 38;
  ctx.beginPath();
  ctx.moveTo(x,y);
  ctx.lineTo(x+length,y);
  ctx.lineTo(x+length-width*1.8,y+width);
  ctx.lineTo(x+width*1.4,y+width);
  ctx.fill();
  ctx.shadowBlur = 0;
  ctx.fillStyle = '#b6bbff77';
  ctx.fillRect(x-80,y-5,length+160,.65);
}
ctx.resetTransform();
const pixels = ctx.getImageData(0,0,canvas.width,canvas.height);
for (let i=0;i<pixels.data.length;i+=4) {
  const x = (i/4 % canvas.width - 1000)/1000;
  const y = (Math.floor(i/4/canvas.width)-438)/610;
  const distance = Math.hypot(x*1.65,y);
  const shade = Math.min(1,.055+distance**3*1.25) * Math.min(1,(1-Math.abs(x))*3);
  const grain = (Math.random()-.5)*20;
  for(let channel=0;channel<3;channel++) {
    pixels.data[i+channel] = (pixels.data[i+channel]+grain)*shade+6;
  }
}
ctx.putImageData(pixels,0,0);
canvas.toBlob(blob => {
  document.body.style.setProperty('--art','url('+URL.createObjectURL(blob)+')');
},'image/webp');

const commands = [
  ['Create Quick Note','notes-icon.png','Notes'],
  ['Start Focus Session','focus-icon.png','Focus'],
  ['Clipboard History','▤','Clipboard'],
  ['Calculator','±','Utilities']
];
const input = document.querySelector('input');
const results = document.querySelector('#results');
const action = document.querySelector('#action');
let selection = 0;
let matches = commands;
let active = false;
let note = '';
let until = 0;
let tick;
function list() {
  clearInterval(tick);
  active = false;
  action.innerHTML = 'Open command <kbd>↵</kbd>';
  matches = commands.filter(command => command.join(' ').toLowerCase().includes(input.value.toLowerCase().trim()));
  results.innerHTML = '<h3>'+(matches.length ? 'Commands' : 'No matches. Try “notes” or “focus”.')+'</h3>';
  selection = 0;
  action.disabled = !matches.length;
  matches.forEach(([name,icon,category],index) => {
    const row = document.createElement('button');
    row.className = 'row'+(index===0?' selected':'');
    const picture = icon.endsWith('.png') ? '<img alt="" src="../../raycast-clone/public/brand/'+icon+'">' :
      '<span class="icon '+(icon==='±'?'purple':'')+'">'+icon+'</span>';
    row.innerHTML = picture+name+'<small>'+category+'</small>';
    row.onclick = () => openCommand(name);
    results.append(row);
  });
}
function openCommand(name) {
  active = true;
  action.innerHTML = 'Back <kbd>Esc</kbd>';
  results.innerHTML = '<h3>'+name+'</h3><div class="detail"></div>';
  const detail = results.lastElementChild;
  if (name === 'Create Quick Note') {
    const area = document.createElement('textarea');
    area.placeholder = 'Write a note for this demo…';
    area.value = note;
    area.oninput = () => note = area.value;
    detail.append(area);
    area.focus();
  } else if (name === 'Start Focus Session') {
    detail.innerHTML = '<output></output><button></button>';
    const update = () => {
      const seconds = Math.ceil((until-Date.now())/1000);
      detail.firstChild.textContent = seconds>0 ? Math.floor(seconds/60)+':'+String(seconds%60).padStart(2,'0') : '25:00';
      detail.lastChild.textContent = seconds>0 ? 'End session' : 'Start timer';
    };
    detail.lastChild.onclick = () => {
      until = until>Date.now() ? 0 : Date.now()+1500000;
      update();
    };
    update();
    tick = setInterval(update,500);
  } else if (name === 'Clipboard History') {
    detail.innerHTML = 'Sample history · Select an item to copy';
    for (const item of ['Design review at 10:30', '#ff6363', 'Alt + Space']) {
      const button = document.createElement('button');
      button.className = 'row';
      button.textContent = item;
      button.onclick = async () => {
        try {
          await navigator.clipboard.writeText(item);
          button.textContent = item+'  ✓';
        } catch { button.textContent = 'Copy unavailable · '+item; }
      };
      detail.append(button);
    }
  } else {
    detail.innerHTML = '<output></output><input aria-label="Calculation" value="128 * 4">';
    const field = detail.lastChild;
    field.oninput = () => {
      const parts = field.value.trim().match(/^(-?\d*\.?\d+)\s*([+*/-])\s*(-?\d*\.?\d+)$/);
      if (!parts) {
        detail.firstChild.textContent = '…';
        return;
      }
      const a = Number(parts[1]), b = Number(parts[3]);
      detail.firstChild.textContent = ({'+':a+b,'-':a-b,'*':a*b,'/':b===0?'Undefined':a/b})[parts[2]];
    };
    field.oninput();
    field.select();
  }
}
function back() {
  input.value = '';
  list();
  input.focus();
}
action.onclick = () => active ? back() : openCommand(matches[selection][0]);
input.oninput = list;
input.onkeydown = event => {
  if (active || !matches.length) return;
  if (event.key==='Enter') action.click();
  if (!['ArrowUp','ArrowDown'].includes(event.key)) return;
  event.preventDefault();
  selection = (selection+(event.key==='ArrowUp'?-1:1)+matches.length)%matches.length;
  results.querySelectorAll('.row').forEach((row,index) => row.classList.toggle('selected',index===selection));
};
document.querySelector('#launcher').onkeydown = event => {
  if (event.key==='Escape') back();
};
document.querySelector('nav a').onclick = () => input.focus({preventScroll:true});
list();
