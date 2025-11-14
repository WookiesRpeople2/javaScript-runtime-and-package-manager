import React from 'react';
import * as ReactDOMServer from 'react-dom/server';

console.log('react-dom/server exports:', Object.keys(ReactDOMServer));

const html = (ReactDOMServer as any).default.renderToString(
  React.createElement('div', null, 'Hello React SSR')
);

console.log(html);


