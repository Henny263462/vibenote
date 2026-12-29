use super::funcs::{known, leads};
use super::token::{Token, tokens};
use super::{Fault, Spot, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Value(Value),
    Name(String),
    Cell(Spot),
    Area(Spot, Spot),
    Call(String, Vec<Node>),
    Minus(Box<Node>),
    Percent(Box<Node>),
    Pair(char, Box<Node>, Box<Node>),
}

const DEEP: usize = 60;

struct Reader {
    tokens: Vec<Token>,
    at: usize,
    deep: usize,
}

pub fn parse(text: &str) -> Result<Node, Fault> {
    let tokens = tokens(text).ok_or(Fault::Syntax)?;
    let mut reader = Reader { tokens, at: 0, deep: 0 };
    let node = reader.compared()?;
    if reader.at == reader.tokens.len() { Ok(node) } else { Err(Fault::Syntax) }
}

fn pair(sign: char, left: Node, right: Node) -> Node {
    Node::Pair(sign, Box::new(left), Box::new(right))
}

fn call(name: &str, node: Node) -> Node {
    Node::Call(name.into(), vec![node])
}

impl Reader {
    fn sign(&self) -> Option<char> {
        if let Some(Token::Sign(sign)) = self.tokens.get(self.at) { Some(*sign) } else { None }
    }

    fn take(&mut self, wanted: &[char]) -> Option<char> {
        let sign = self.sign().filter(|sign| wanted.contains(sign))?;
        self.at += 1;
        Some(sign)
    }

    fn chain(&mut self, signs: &[char], next: fn(&mut Self) -> Result<Node, Fault>) -> Result<Node, Fault> {
        let mut node = next(self)?;
        while let Some(sign) = self.take(signs) {
            node = pair(if sign == ':' { '/' } else { sign }, node, next(self)?);
        }
        Ok(node)
    }

    fn compared(&mut self) -> Result<Node, Fault> {
        self.deep += 1;
        if self.deep > DEEP {
            return Err(Fault::Syntax);
        }
        let node = self.chain(&['=', '≠', '<', '>', '≤', '≥'], |reader| reader.chain(&['&'], Self::sum));
        self.deep -= 1;
        node
    }

    fn sum(&mut self) -> Result<Node, Fault> {
        self.chain(&['+', '-'], Self::product)
    }

    fn product(&mut self) -> Result<Node, Fault> {
        let mut node = self.signed()?;
        loop {
            if let Some(sign) = self.take(&['*', '/', ':']) {
                node = pair(if sign == ':' { '/' } else { sign }, node, self.signed()?);
            } else if matches!(self.tokens.get(self.at), Some(Token::Name(name)) if name == "mod") {
                self.at += 1;
                node = Node::Call("mod".into(), vec![node, self.signed()?]);
            } else if self.is_factor() {
                node = pair('*', node, self.power()?);
            } else {
                return Ok(node);
            }
        }
    }

    fn is_factor(&self) -> bool {
        match self.tokens.get(self.at) {
            Some(Token::Name(name)) => leads(name) || known(name).is_none(),
            Some(Token::Sign(sign)) => matches!(sign, '(' | '√'),
            _ => false,
        }
    }

    fn signed(&mut self) -> Result<Node, Fault> {
        match self.take(&['-', '+']) {
            Some('-') => Ok(Node::Minus(Box::new(self.signed()?))),
            Some(_) => self.signed(),
            None => self.power(),
        }
    }

    fn power(&mut self) -> Result<Node, Fault> {
        let mut node = self.atom()?;
        loop {
            node = match self.take(&['^', '²', '³', '!', '%', '°']) {
                Some('^') => return Ok(pair('^', node, self.signed()?)),
                Some('²') => pair('^', node, Node::Value(Value::Number(2.))),
                Some('³') => pair('^', node, Node::Value(Value::Number(3.))),
                Some('!') => call("fact", node),
                Some('%') => Node::Percent(Box::new(node)),
                Some(_) => call("rad", node),
                None => return Ok(node),
            }
        }
    }

    fn atom(&mut self) -> Result<Node, Fault> {
        let token = self.tokens.get(self.at).cloned().ok_or(Fault::Syntax)?;
        self.at += 1;
        match token {
            Token::Number(number) => Ok(Node::Value(Value::Number(number))),
            Token::Text(text) => Ok(Node::Value(Value::Text(text))),
            Token::Sign('(') => {
                let node = self.compared()?;
                self.take(&[')']).ok_or(Fault::Syntax)?;
                Ok(node)
            }
            Token::Sign('√') => Ok(call("sqrt", self.power()?)),
            Token::Sign(_) => Err(Fault::Syntax),
            Token::Name(name) => self.named(&name),
        }
    }

    fn named(&mut self, name: &str) -> Result<Node, Fault> {
        if let Some(function) = known(name) {
            if self.take(&['(']).is_some() {
                return Ok(Node::Call(function.into(), self.parts()?));
            }
            if matches!(self.tokens.get(self.at), Some(Token::Name(word)) if matches!(word.as_str(), "aus" | "von" | "of")) {
                self.at += 1;
            }
            if self.at < self.tokens.len() && leads(name) {
                return Ok(call(function, self.power()?));
            }
        }
        let Some(from) = Spot::read(name) else { return Ok(Node::Name(name.into())) };
        if self.sign() == Some(':')
            && let Some(Token::Name(other)) = self.tokens.get(self.at + 1)
            && let Some(to) = Spot::read(other)
        {
            self.at += 2;
            let low = Spot { row: from.row.min(to.row), column: from.column.min(to.column) };
            return Ok(Node::Area(low, Spot { row: from.row.max(to.row), column: from.column.max(to.column) }));
        }
        Ok(Node::Cell(from))
    }

    fn parts(&mut self) -> Result<Vec<Node>, Fault> {
        let mut out = Vec::new();
        if self.take(&[')']).is_some() {
            return Ok(out);
        }
        loop {
            out.push(self.compared()?);
            match self.take(&[',', ';', ')']) {
                Some(')') => return Ok(out),
                Some(_) => {}
                None => return Err(Fault::Syntax),
            }
        }
    }
}
