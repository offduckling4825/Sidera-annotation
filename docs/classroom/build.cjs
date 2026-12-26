// Run node docs/classroom/build.cjs [--pdf] [output-folder] from the project.
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const args = process.argv.slice(2);
const output = path.resolve(args.find(a => a !== '--pdf') || 'output/pdf');
const title = '星罗教室手册';
const target = path.join(output, title + '.html');
const read = file => fs.readFileSync(path.join(__dirname, file), 'utf8');
const html = read('index.html')
  .replace('<link rel="stylesheet" href="guide.css">', () => '<style>\n' + read('guide.css') + '</style>')
  .replace('<script src="guide.js"></script>', () => '<script>\n' + read('guide.js') + '</script>')
  .replace(/src="([^"]+\.png)"/g, (_, file) => {
    const data = fs.readFileSync(path.join(__dirname, file));
    return 'src="data:image/png;base64,' + data.toString('base64') + '"';
  });
fs.mkdirSync(output, {recursive:true});
fs.writeFileSync(target, html);
console.log(target);

async function printBooks() {
  const {chromium} = require('playwright');
  const browser = await chromium.launch({headless:true,executablePath:process.env.CHROME_PATH || undefined});
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', err => errors.push(err.message));
    await page.goto(pathToFileURL(target).href);
    await page.emulateMedia({media:'print'});
    await page.evaluate(async () => {
      await document.fonts.ready;
      if (!document.body.classList.contains('ready') ||
          [...document.querySelectorAll('figure img')].some(i => !i.naturalWidth)) {
        throw new Error('正文或配图加载失败');
      }
    });
    if (errors.length) throw new Error(errors.join('\n'));
    const books = await page.evaluate(() =>
      [{role:'all',name:'全册'}, ...[...document.querySelectorAll('section')].map(s => s.dataset).map(({role,name})=>({role,name}))]);
    for (const {role,name} of books) {
      const book = title + '·' + name;
      const sheets = await page.evaluate(async ({role,book}) => {
        document.body.dataset.print = role;
        document.title = book;
        await document.fonts.ready;
        return [...document.querySelectorAll('article')].filter(e => e.offsetHeight)
          .map(e => ({id:e.id,mm:Math.round(e.offsetHeight * 25.4/96*10)/10,
            gap:Math.round(((e.querySelector('footer')?.offsetTop || e.offsetHeight-65) -
            (([...e.children].filter(c => c.offsetHeight && c.tagName !== 'FOOTER').pop()).getBoundingClientRect().bottom - e.getBoundingClientRect().top)) * 25.4/96)}));
      }, {role,book});
      const over = sheets.filter(s => s.mm > 297 || s.gap < 1);
      if (over.length) throw new Error('请检查分页 ' + JSON.stringify(over));
      await page.pdf({path:path.join(output,book+'.pdf'), preferCSSPageSize:true,printBackground:true,outline:true,tagged:true});
      console.log(book, sheets.length + ' 页');
    }
  } finally {
    await browser.close();
  }
}
if (args.includes('--pdf')) printBooks().catch(err => {console.error(err); process.exitCode=1;});
